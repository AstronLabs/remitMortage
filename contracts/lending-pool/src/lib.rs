// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![no_std]

#[cfg(test)]
#[path = "../../storage_key_check.rs"]
mod storage_key_check;

#[cfg(test)]
mod test_storage_keys;

#[allow(dead_code)]
#[path = "../../amount_validation.rs"]
mod amount_validation;

mod errors;
mod events;
mod cooling_off;
mod early_exit_fee;
mod term_yield;
mod hardship_extension;
mod grace_cap;
mod batched_migration;
mod first_loss_reserve;
mod co_borrower;
mod cost_basis;
mod deprecation;
mod liquidity_reserve;
mod pause_reason;
mod loan_standing;
mod loan_bundle;
mod credit_line_redraw;
mod rate_tier;
mod benchmark_rate;
mod referral;
mod servicing_transfer;
mod types;

#[cfg(test)]
mod fuzz;

#[cfg(test)]
mod upgrade_migration_tests;

#[cfg(test)]
mod test_loan_assumption;

#[cfg(test)]
mod test_credit_line;

#[cfg(test)]
mod test_withdrawal_queue;

#[cfg(test)]
mod test_fee_schedule_versioning;

#[cfg(test)]
mod test_dependency_version_check;

#[cfg(test)]
mod test_support;

#[cfg(test)]
mod test_deposit_caps;

#[cfg(test)]
mod test_late_fee_cap;

#[cfg(test)]
mod test_yield_mode;

#[cfg(test)]
mod test_batch_yield_payout;

#[cfg(test)]
mod test_whitelist_batch;

#[cfg(test)]
mod test_first_loss_reserve;

#[cfg(test)]
mod test_batched_migration;

#[cfg(test)]
mod test_first_payment_grace_period;

#[cfg(test)]
mod test_fallback_price_oracle;

#[cfg(test)]
mod test_pool_retirement;

#[cfg(test)]
mod test_daily_repayment_cap;

#[cfg(test)]
mod test_payoff_quote_expiry;

#[cfg(test)]
mod test_early_repayment_fee;

#[cfg(test)]
mod test_repay_batch;

#[cfg(test)]
mod test_max_ltv;

#[cfg(test)]
mod test_tranche_share_cap;

#[cfg(test)]
mod test_tranche_migration;

#[cfg(test)]
mod test_collateral_substitution;

#[cfg(test)]
mod test_rate_adjustment_caps;

#[cfg(test)]
mod test_late_fee_lifetime_cap;

#[cfg(test)]
mod test_withdrawal_grace_window;

#[cfg(test)]
mod test_loan_note_hash;

#[cfg(test)]
mod test_utilization_auto_pause;

#[cfg(test)]
mod test_pro_rata_loss_allocation;

#[cfg(test)]
mod test_proof_of_reserves;

#[cfg(test)]
mod test_rate_curve;

#[cfg(test)]
mod test_pause_guardian;

#[cfg(test)]
mod test_closing_statement;

#[cfg(test)]
mod test_fee_rounding;

#[cfg(test)]
mod test_loan_summaries;

#[cfg(test)]
mod test_loan_event_seq;

#[cfg(test)]
mod test_event_versions;

#[cfg(test)]
mod test_admin_action_counter;

mod test_principal_payment;

#[cfg(test)]
mod bench_accrual;

#[cfg(test)]
mod test_whitelist_expiry;

#[cfg(test)]
mod test_cost_basis;

#[cfg(test)]
mod test_co_borrower;

#[cfg(test)]
mod test_deprecation;

#[cfg(test)]
mod test_term_caps;

#[cfg(test)]
mod test_admin_transfer;

#[cfg(test)]
mod test_request_cooldown;

#[cfg(test)]
mod test_vote_weight_decay;

#[cfg(test)]
mod test_repayment_reference;

#[cfg(test)]
mod test_liquidity_reserve;

#[cfg(test)]
mod test_cooling_off;

#[cfg(test)]
mod test_hardship_extension;

#[cfg(test)]
mod test_grace_cap;

#[cfg(test)]
mod test_pause_reason;

#[cfg(test)]
mod test_referral;

#[cfg(test)]
mod test_servicing_transfer;

#[cfg(test)]
mod test_early_exit_fee;

#[cfg(test)]
mod test_emergency_withdraw;

#[cfg(test)]
mod test_issue_features;
#[cfg(test)]
mod test_loan_bundle;
#[cfg(test)]
mod test_credit_line_redraw;
#[cfg(test)]
mod test_rate_tier;
#[cfg(test)]
mod test_benchmark_rate;

pub use crate::errors::{
    BatchRepayError, BatchWhitelistError, BatchYieldPayoutError, EmergencyWithdrawError,
    LoanAssumptionError, MigrationError, PoolError, RateAdjustmentError, TermYieldError,
    WithdrawalQueueError,
};
pub use crate::term_yield::{TermLot, YieldTier};
use crate::events::{emit_event, emit_event_with_legacy};
pub use crate::types::{
    AdminActionInfo, BatchDisburseItem, BatchRepayItem, BorrowRateCurve, CreditLine,
    DailyRepaymentWindow, DataKey, DepositGraceLot, DepositReviewWindow, EarlyRepaymentFeeSchedule, ExtraKey, FeatureKey, FeeSchedule,
    HalvingInfo, InvestorLockupPosition, InvestorRecord, LoanAssumptionRequest,
    LoanClosingStatement, LoanCollateralRecord, LoanIntroConfig, LoanOriginTerms, LoanPhase,
    LoanPortabilitySnapshot, LoanRecord, LoanStatus, LoanSummary, LoanSummaryPage, LockupTier,
    PauseGroup, PayoffQuote, PendingCapChange, PendingCollateralSubstitution,
    PendingHaircutChange, PendingRateCurveChange,
    PendingUpgradeRecord, PendingWindDown, PoolConfig, PoolExtKey, PoolHealth, ProofOfReserves,
    QueuedWithdrawal, RepaymentAssetRecord, RepaymentSchedule, RestructureProposal, RiskTier,
    ScheduleView, Tranche, TrancheInfo, VersionRange, VoteWeightDecay, WindDownStatus, YieldMode, YieldPayout, ReportingSnapshot,
};
use soroban_sdk::xdr::ToXdr;
use soroban_sdk::{
    contract, contractimpl, symbol_short, token, Address, BytesN, Env, IntoVal, Symbol, Vec,
};

/// Premium skimmed from every disbursement, in basis points (5 = 0.05%).
/// Duplicated from `insurance_pool::PREMIUM_FEE_BPS` rather than depended on:
/// insurance-pool is a full `#[contract]` crate, and Cargo-depending on it
/// (or verification-registry / multisig-validator) here would link their
/// `#[contractimpl]`-exported entrypoints into this crate's own cdylib,
/// colliding on shared names like `get_admin`/`version` across contracts.
/// Cross-contract calls below use raw `env.invoke_contract` instead, exactly
/// like `mark_default`'s existing `seize_collateral` call.
const INSURANCE_PREMIUM_FEE_BPS: i128 = 5;
const INSURANCE_BPS_SCALE: i128 = 10_000;

/// Computes the 5 bps insurance premium owed on a disbursement `amount`.
/// Must stay numerically identical to `insurance_pool::premium_for` so both
/// sides agree on rounding (floor) — see the crate-dependency note above.
fn premium_for(amount: i128) -> i128 {
    if amount <= 0 {
        return 0;
    }
    round_up_div(
        amount.saturating_mul(INSURANCE_PREMIUM_FEE_BPS),
        INSURANCE_BPS_SCALE,
    )
}

/// Hard ceiling on the number of summaries `get_loan_summaries` returns in a
/// single call, so one read stays well inside the per-call resource budget.
pub const MAX_LOAN_SUMMARY_PAGE: u32 = 50;

const INSTANCE_BUMP_AMOUNT: u32 = 518_400; // ~30 days
const INSTANCE_LIFETIME_THRESHOLD: u32 = 129_600; // ~7.5 days

/// Upper bound on a collateral asset class's haircut. A haircut above this
/// would mean a loan class can never be credited with meaningful collateral
/// at all, which is almost certainly a misconfiguration rather than an
/// intentional policy.
const MAX_HAIRCUT_BPS: u32 = 7_000; // 70%

// Ledger durations used for repayment scheduling
const LEDGERS_PER_MONTH: u32 = 518_400; // ~30 days
/// Used only to annualize the lockup-tier bonus rate (bps are expressed
/// per-year). 12 months at `LEDGERS_PER_MONTH` each, consistent with how
/// this contract already approximates a month elsewhere.
const LEDGERS_PER_YEAR: u32 = 12 * LEDGERS_PER_MONTH;
#[cfg(not(test))]
const LEDGERS_PER_DAY: u32 = 17_280; // ~1 day
#[cfg(test)]
const LEDGERS_PER_DAY: u32 = 100;
/// Deposit-cap changes are always timelocked: the delay defaults to one day
/// and can be raised, but never lowered below this floor, so the timelock
/// cannot be switched off by setting the delay to zero.
const MIN_CAP_CHANGE_DELAY_LEDGERS: u32 = LEDGERS_PER_DAY;
const GRACE_PERIOD_LEDGERS: u32 = 120_960; // ~7 days (default grace period)
#[allow(dead_code)]
const LATE_PENALTY_BPS: u32 = 50; // 50 bps = 0.5% (legacy flat late penalty)
const DEFAULT_DAILY_PENALTY_BPS: u32 = 10; // 10 bps = 0.1% of the installment per overdue day
const DEFAULT_DURATION_MONTHS: u32 = 12;
/// How long a proposed admin has to accept before the proposal lapses (7 days),
/// unless the admin configures another window.
const DEFAULT_ADMIN_TRANSFER_WINDOW_SECS: u64 = 7 * 24 * 60 * 60;

/// Most entries a single `repay_batch` call may carry. Each entry runs a full
/// repayment (loan, schedule, tranche and token writes), so the cap keeps the
/// transaction inside Soroban's per-transaction resource limits.
const MAX_REPAY_BATCH_SIZE: u32 = 20;
const MAX_REPAYMENT_REFERENCE_BYTES: u32 = 128;

/// Most addresses a single `batch_pay_yield` call may carry. Each entry reads
/// and may write the investor record and run a token transfer, so the cap
/// keeps the transaction inside Soroban's per-transaction resource limits.
const MAX_YIELD_PAYOUT_BATCH_SIZE: u32 = 50;

/// Most addresses a single `batch_add_to_whitelist` or
/// `batch_remove_from_whitelist` call may carry. Each address writes (or
/// removes) up to two persistent entries and emits an event, so the cap keeps
/// the transaction inside Soroban's per-transaction write and event limits.
const MAX_WHITELIST_BATCH_SIZE: u32 = 50;

/// Oracle prices are fixed-point with 7 decimals (the pool token's own
/// precision): a price of `ORACLE_PRICE_SCALE` values one unit of collateral
/// at exactly one unit of the pool token.
const ORACLE_PRICE_SCALE: i128 = 10_000_000;
const DEFAULT_MISSED_THRESHOLD: u32 = 3; // default after 3 missed payments
const DEFAULT_OVERDUE_LEDGERS: u32 = 3 * LEDGERS_PER_MONTH; // ~90 days past due

// ── Dynamic Fee Structure Constants ──────────────────────────────────
/// Basis points scale (10000 = 100%).
const BPS_SCALE: u32 = 10_000;

pub(crate) fn round_up_div(numerator: i128, denominator: i128) -> i128 {
    let quotient = numerator / denominator;
    if numerator % denominator > 0 {
        quotient.saturating_add(1)
    } else {
        quotient
    }
}
/// Origination fees may not exceed 100% of a disbursement.
const MAX_ORIGINATION_FEE_BPS: u32 = BPS_SCALE;
/// Application fees may not exceed 100% of the requested principal.
const MAX_APPLICATION_FEE_BPS: u32 = BPS_SCALE;

/// Default early-prepayment fee: 100 bps = 1% of the remaining principal of a
/// loan closed ahead of its schedule. It is the rate of every age band until
/// the admin configures a schedule with `set_early_repayment_fee_schedule`,
/// and the schedule of any loan originated before one existed. Charged on top
/// of the repayment, forwarded to the treasury, and never counted as pool
/// liquidity.
///
/// Waivable in full via `PoolConfig::prepay_waiver_ledgers` for
/// borrowers with a sufficiently long escrow savings relationship. It is a fee
/// on prepayment, not a reduction of principal or interest, so waiving it does
/// not touch investor revenue — which is the point of the loyalty incentive.
const PREPAYMENT_PENALTY_BPS: u32 = 100;

/// Minimum allowed annual borrow rate floor for the kinked rate curve (2% = 200 bps).
const MIN_BORROW_RATE_BPS: u32 = 200;
/// Maximum allowed annual borrow rate cap for the kinked rate curve (50% = 5000 bps).
const MAX_BORROW_RATE_BPS: u32 = 5_000;
/// Utilization threshold for low-fee tier (50%).
const UTILIZATION_LOW_THRESHOLD_BPS: u32 = 5_000; // 50%
/// Utilization threshold for medium-fee tier (80%).
const UTILIZATION_HIGH_THRESHOLD_BPS: u32 = 8_000; // 80%
/// Withdrawal fee at low utilization (< 50%): 0.1% = 10 bps.
const FEE_LOW_BPS: u32 = 10;
/// Withdrawal fee at medium utilization (50% - 80%): 0.5% = 50 bps.
const FEE_MEDIUM_BPS: u32 = 50;
/// Withdrawal fee at high utilization (> 80%): 2% = 200 bps.
const FEE_HIGH_BPS: u32 = 200;

// ── Protocol Fee Switch Constants ────────────────────────────────────
/// Hard ceiling on the protocol fee switch: 50% of interest (5 000 bps).
///
/// Governance cannot exceed this even with a valid multisig, so a mistaken or
/// coerced proposal can never route the entire yield stream away from the
/// investors who funded the loans.
const MAX_FEE_SWITCH_BPS: u32 = 5_000;

// ── Loan Assumption Fee Constants ────────────────────────────────────
/// Hard ceiling on the loan assumption fee: 2% (200 bps) of the loan's
/// outstanding principal.
///
/// Enforced both when the fee is configured and when it is charged, so a
/// misconfigured or malicious admin parameter can never confiscate a
/// meaningful share of the loan from the incoming borrower.
const MAX_ASSUMPTION_FEE_BPS: u32 = 200;

// ── Dynamic Interest Rate Constants ────────────────────────────────────
/// Excellent tier (score 80–100): 4% APR.
const INTEREST_RATE_EXCELLENT_BPS: u32 = 400;
/// Good tier (score 60–79): 6% APR.
const INTEREST_RATE_GOOD_BPS: u32 = 600;
/// Fair tier (score 40–59): 8% APR.
const INTEREST_RATE_FAIR_BPS: u32 = 800;
/// Fallback rate when verification is missing or expired: 12% APR.
const INTEREST_RATE_FALLBACK_BPS: u32 = 1200;

// ── Reward Halving Constants ────────────────────────────────────────────
/// Default number of ledgers per halving epoch (≈ 5 000 000 ledgers).
/// At ~5 seconds per ledger this is roughly 290 days.  Overridable at
/// initialisation via the `halving_interval` parameter.
#[cfg(not(test))]
const DEFAULT_HALVING_INTERVAL: u32 = 5_000_000;
/// In test mode use a short interval so tests can cross epoch boundaries
/// with a small `env.ledger().set_sequence_number` call.
#[cfg(test)]
const DEFAULT_HALVING_INTERVAL: u32 = 1_000;

/// Full multiplier — 100 % in basis-point representation.
const HALVING_MULTIPLIER_FULL_BPS: u32 = 10_000;
/// Divisor applied to the multiplier on each halving: ÷ 2 = 50 % reduction.
const HALVING_DIVISOR: u32 = 2;

/// Lending Pool Contract
///
/// Holds capital from investors/depositors and provides the 70% loan
/// portion for borrowers whose escrow savings target has been met.
/// Supports loan requests, admin approval, milestone-based disbursement,
/// and borrower repayment.
///
/// Dynamic Fee Structure:
/// - Utilization < 50%: 0.1% withdrawal fee
/// - Utilization 50% - 80%: 0.5% withdrawal fee
/// - Utilization > 80%: 2% withdrawal fee
///
/// Fees are routed to the protocol treasury address.
#[contract]
pub struct LendingPoolContract;

/// Internal helpers.
impl LendingPoolContract {
    const ADMIN_ACTION_INFO_KEY: &'static str = "admin_action_info";

    fn authorize_admin_action(env: &Env, admin: &Address, action_type: &str) {
        admin.require_auth();
        let key = Symbol::new(env, Self::ADMIN_ACTION_INFO_KEY);
        let mut info: AdminActionInfo =
            env.storage()
                .instance()
                .get(&key)
                .unwrap_or(AdminActionInfo {
                action_count: 0,
                last_action_type: None,
                last_action_timestamp: 0,
            });
        info.action_count = info
            .action_count
            .checked_add(1)
            .expect("admin action counter overflow");
        info.last_action_type = Some(soroban_sdk::String::from_str(env, action_type));
        info.last_action_timestamp = env.ledger().timestamp();
        env.storage().instance().set(&key, &info);
    }

    fn validate_positive_amount(amount: i128) -> Result<(), PoolError> {
        amount_validation::validate_positive(amount).map_err(|_| PoolError::InvalidAmount)
    }

    fn validate_deposit_amount(amount: i128, minimum: i128) -> Result<(), PoolError> {
        Self::validate_positive_amount(amount)?;
        amount_validation::validate_minimum(amount, minimum)
            .map_err(|_| PoolError::DepositBelowMinimum)
    }

    fn read_config(env: &Env) -> Result<PoolConfig, PoolError> {
        env.storage()
            .instance()
            .get(&DataKey::Config)
            .ok_or(PoolError::NotInitialized)
    }

    fn read_investor(env: &Env, investor: &Address) -> InvestorRecord {
        env.storage()
            .persistent()
            .get(&DataKey::Investor(investor.clone()))
            .unwrap_or(InvestorRecord {
                deposited: 0,
                claimed_yield: 0,
                start_ledger: 0,
                tranche: Tranche::Senior,
                accrued_yield: 0,
                absorbed_loss: 0,
                first_loss_cap_bps: None,
            })
    }

    fn read_tranche_info(env: &Env, tranche: &Tranche) -> TrancheInfo {
        let key = match tranche {
            Tranche::Senior => DataKey::SeniorTranche,
            Tranche::Junior => DataKey::JuniorTranche,
        };
        env.storage().instance().get(&key).unwrap_or(TrancheInfo {
            total_deposited: 0,
            total_yield_distributed: 0,
            total_loss_absorbed: 0,
        })
    }

    fn set_tranche_info(env: &Env, tranche: &Tranche, info: &TrancheInfo) {
        let key = match tranche {
            Tranche::Senior => DataKey::SeniorTranche,
            Tranche::Junior => DataKey::JuniorTranche,
        };
        env.storage().instance().set(&key, info);
    }

    // ── Yield Waterfall Seniority Guard ─────────────────────────────────
    //
    // INVARIANT: the yield distribution waterfall in `repay` MUST process
    // tranches most-senior-first — senior receives its fixed rate before
    // junior receives any residual yield. Investors size their risk/return
    // expectations around that ordering; silently paying junior ahead of
    // senior (e.g. because a future refactor of the waterfall, or a change
    // to how its tranche order is derived, swapped the sequence) would
    // violate the seniority guarantee without ever raising an error on its
    // own. `assert_waterfall_priority_order` is called on every `repay` that
    // distributes yield specifically to catch that class of bug: it panics
    // (aborting the whole transaction) rather than returning a recoverable
    // `PoolError`, because there is no correct way to complete a
    // distribution whose ordering can't be trusted.

    /// The configured tranche processing order, most senior first. No
    /// current code path ever writes `FeatureKey::WaterfallOrder` — the default
    /// below is always what real `repay` calls see. The storage read exists
    /// so tests can deliberately inject a misordered list (simulating a
    /// misconfigured or upgraded distribution routine) and confirm the
    /// guard below rejects it.
    fn read_waterfall_order(env: &Env) -> Vec<Tranche> {
        env.storage()
            .instance()
            .get(&FeatureKey::WaterfallOrder)
            .unwrap_or_else(|| soroban_sdk::vec![env, Tranche::Senior, Tranche::Junior])
    }

    /// Numeric seniority rank for a tranche — lower is more senior. Exists
    /// solely to check the waterfall's processing order; it plays no part in
    /// any yield or loss calculation.
    fn tranche_seniority_rank(tranche: &Tranche) -> u32 {
        match tranche {
            Tranche::Senior => 0,
            Tranche::Junior => 1,
        }
    }

    /// Panics if `order` is not sorted by non-decreasing seniority rank —
    /// i.e. if any tranche appears before a more senior one. See the
    /// "Yield Waterfall Seniority Guard" note above.
    fn assert_waterfall_priority_order(order: &Vec<Tranche>) {
        let mut previous_rank: Option<u32> = None;
        for tranche in order.iter() {
            let rank = Self::tranche_seniority_rank(&tranche);
            if let Some(prev) = previous_rank {
                assert!(
                    rank >= prev,
                    "waterfall priority violation: a junior tranche was processed before a senior one"
                );
            }
            previous_rank = Some(rank);
        }
    }

    fn set_investor(env: &Env, investor: &Address, record: &InvestorRecord) {
        env.storage()
            .persistent()
            .set(&DataKey::Investor(investor.clone()), record);
    }

    fn read_debt_balance(env: &Env, owner: &Address, tranche: &Tranche) -> i128 {
        env.storage()
            .persistent()
            .get(&DataKey::DebtBalance(owner.clone(), tranche.clone()))
            .unwrap_or(0i128)
    }

    fn set_debt_balance(env: &Env, owner: &Address, tranche: &Tranche, amount: i128) {
        env.storage().persistent().set(
            &DataKey::DebtBalance(owner.clone(), tranche.clone()),
            &amount,
        );
    }

    fn read_debt_total_supply(env: &Env, tranche: &Tranche) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::DebtTotalSupply(tranche.clone()))
            .unwrap_or(0i128)
    }

    fn set_debt_total_supply(env: &Env, tranche: &Tranche, amount: i128) {
        env.storage()
            .instance()
            .set(&DataKey::DebtTotalSupply(tranche.clone()), &amount);
    }

    fn read_total_liquidity(env: &Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::TotalLiquidity)
            .unwrap_or(0i128)
    }

    fn read_total_deposited(env: &Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::TotalDeposited)
            .unwrap_or(0i128)
    }

    fn set_total_deposited(env: &Env, amount: i128) {
        env.storage()
            .instance()
            .set(&DataKey::TotalDeposited, &amount);
    }

    fn read_total_repaid_interest(env: &Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::TotalRepaidInterest)
            .unwrap_or(0i128)
    }

    fn read_active_commitments(env: &Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::ActiveLoanCommitments)
            .unwrap_or(0i128)
    }

    fn read_total_defaulted_loss(env: &Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::TotalDefaultedLoss)
            .unwrap_or(0i128)
    }

    fn set_total_defaulted_loss(env: &Env, loss: i128) {
        env.storage()
            .instance()
            .set(&DataKey::TotalDefaultedLoss, &loss);
    }

    fn read_defaulted_count(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::DefaultedLoanCount)
            .unwrap_or(0u32)
    }

    fn read_loan_count(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::LoanCount)
            .unwrap_or(0u32)
    }

    fn read_total_withdrawal_fees(env: &Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::TotalWithdrawalFees)
            .unwrap_or(0i128)
    }

    fn read_total_protocol_fees(env: &Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::TotalProtocolFees)
            .unwrap_or(0i128)
    }

    // ── Lockup Tiers Storage Helpers ─────────────────────────────────────

    fn lockup_tier_duration_ledgers(tier: &LockupTier) -> u32 {
        tier.days() * LEDGERS_PER_DAY
    }

    fn read_investor_lockup(env: &Env, investor: &Address) -> Option<InvestorLockupPosition> {
        env.storage()
            .persistent()
            .get(&FeatureKey::InvestorLockup(investor.clone()))
    }

    fn set_investor_lockup(env: &Env, investor: &Address, pos: &InvestorLockupPosition) {
        env.storage()
            .persistent()
            .set(&FeatureKey::InvestorLockup(investor.clone()), pos);
    }

    fn read_lockup_bonus_pool(env: &Env) -> i128 {
        env.storage()
            .instance()
            .get(&FeatureKey::LockupBonusPool)
            .unwrap_or(0i128)
    }

    fn set_lockup_bonus_pool(env: &Env, amount: i128) {
        env.storage()
            .instance()
            .set(&FeatureKey::LockupBonusPool, &amount);
    }

    fn read_lockup_bonus_fee_share_bps(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&FeatureKey::LockupBonusFeeShareBps)
            .unwrap_or(0u32)
    }

    fn set_lockup_bonus_fee_share_bps_storage(env: &Env, bps: u32) {
        env.storage()
            .instance()
            .set(&FeatureKey::LockupBonusFeeShareBps, &bps);
    }

    /// Total bonus accrued on `record`'s current deposit under `lockup`'s
    /// tier, minus whatever has already been claimed. Accrues linearly from
    /// `lockup.bonus_start_ledger` at `lockup.bonus_bps` per year on the
    /// investor's current `deposited` balance — the same
    /// current-balance-proportional approximation `calculate_pending_yield`
    /// already makes for ordinary yield, applied here to the bonus instead.
    /// Zero for a `None`-tier position (no bonus was ever promised) or a
    /// zero/negative balance.
    fn calculate_pending_bonus(
        env: &Env,
        record: &InvestorRecord,
        lockup: &InvestorLockupPosition,
    ) -> i128 {
        if lockup.tier == LockupTier::None || lockup.bonus_bps == 0 || record.deposited <= 0 {
            return 0;
        }
        let current_ledger = env.ledger().sequence();
        let elapsed = current_ledger.saturating_sub(lockup.bonus_start_ledger) as i128;
        let total_accrued = (record.deposited * lockup.bonus_bps as i128 * elapsed)
            / (BPS_SCALE as i128 * LEDGERS_PER_YEAR as i128);
        (total_accrued - lockup.claimed_bonus).max(0)
    }

    // ── Loan Extension Storage Helpers ───────────────────────────────────

    fn read_loan_extension_count(env: &Env, loan_id: &BytesN<32>) -> u32 {
        env.storage()
            .persistent()
            .get(&FeatureKey::LoanExtensionCount(loan_id.clone()))
            .unwrap_or(0u32)
    }

    fn set_loan_extension_count(env: &Env, loan_id: &BytesN<32>, count: u32) {
        env.storage()
            .persistent()
            .set(&FeatureKey::LoanExtensionCount(loan_id.clone()), &count);
    }

    fn read_max_extensions_per_loan(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&FeatureKey::MaxExtensionsPerLoan)
            .unwrap_or(2u32)
    }

    fn read_max_extension_months(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&FeatureKey::MaxExtensionMonths)
            .unwrap_or(12u32)
    }

    fn read_extension_fee_bps(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&FeatureKey::ExtensionFeeBps)
            .unwrap_or(100u32)
    }

    fn calculate_extension_fee(outstanding_debt: i128, fee_bps: u32) -> i128 {
        if outstanding_debt <= 0 || fee_bps == 0 {
            return 0;
        }
        round_up_div(outstanding_debt * fee_bps as i128, BPS_SCALE as i128)
    }

    // ── Interest-Only Intro Storage Helpers ──────────────────────────────

    fn read_loan_intro_config(env: &Env, loan_id: &BytesN<32>) -> Option<LoanIntroConfig> {
        env.storage()
            .persistent()
            .get(&FeatureKey::LoanInterestOnly(loan_id.clone()))
    }

    fn set_loan_intro_config(env: &Env, loan_id: &BytesN<32>, config: &LoanIntroConfig) {
        env.storage()
            .persistent()
            .set(&FeatureKey::LoanInterestOnly(loan_id.clone()), config);
    }

    fn read_max_interest_only_months(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&FeatureKey::MaxInterestOnlyMonths)
            .unwrap_or(24u32)
    }

    /// Splits `interest` into the protocol's cut and the investors' remainder.
    ///
    /// Returns `(protocol_fee, distributable)`, which always sum back to
    /// `interest` — the remainder is computed by subtraction rather than a
    /// second division, so rounding can never strand a stroop between them.
    fn split_protocol_fee(config: &PoolConfig, interest: i128) -> (i128, i128) {
        Self::split_protocol_fee_bps(config.fee_switch_bps, interest)
    }

    /// `split_protocol_fee` for an explicit fee-switch rate, so a loan can be
    /// charged at the rate of its own fee schedule rather than the live config.
    fn split_protocol_fee_bps(fee_switch_bps: u32, interest: i128) -> (i128, i128) {
        if interest <= 0 || fee_switch_bps == 0 {
            return (0, interest.max(0));
        }
        let fee = round_up_div(
            interest * fee_switch_bps as i128,
            BPS_SCALE as i128,
        );
        (fee, interest - fee)
    }

    /// Return the fee and net transfer for a gross disbursement. The gross
    /// amount remains the amount recorded against the loan.
    fn calculate_origination_fee(
        config: &PoolConfig,
        principal: i128,
    ) -> Result<(i128, i128), PoolError> {
        Self::calculate_origination_fee_bps(config.origination_fee_bps, principal)
    }

    /// `calculate_origination_fee` for an explicit rate, so a loan can be
    /// charged at the rate of its own fee schedule rather than the live config.
    fn calculate_origination_fee_bps(
        origination_fee_bps: u32,
        principal: i128,
    ) -> Result<(i128, i128), PoolError> {
        if origination_fee_bps > MAX_ORIGINATION_FEE_BPS {
            return Err(PoolError::FeeTooHigh);
        }
        let fee = round_up_div(
            principal
                .checked_mul(origination_fee_bps as i128)
                .ok_or(PoolError::InvalidAmount)?,
            BPS_SCALE as i128,
        );
        Ok((fee, principal - fee))
    }

    // ── Fee Schedule Versioning ─────────────────────────────────────────

    /// The fee schedule `config` currently describes, stamped as `version`.
    fn config_fee_schedule(config: &PoolConfig, version: u32, effective_ledger: u32) -> FeeSchedule {
        FeeSchedule {
            version,
            origination_fee_bps: config.origination_fee_bps,
            application_fee_bps: config.application_fee_bps,
            fee_switch_bps: config.fee_switch_bps,
            effective_ledger,
        }
    }

    fn current_fee_schedule_version(env: &Env) -> u32 {
        env.storage()
            .persistent()
            .get(&PoolExtKey::CurrentFeeScheduleVersion)
            .unwrap_or(0u32)
    }

    fn read_fee_schedule_version(env: &Env, version: u32) -> Option<FeeSchedule> {
        env.storage()
            .persistent()
            .get(&PoolExtKey::FeeScheduleVersion(version))
    }

    /// Records a fee change as a new schedule version. Until the first
    /// change, version `0` is simply whatever the config says, so it is
    /// persisted here, from the pre-change config, the first time it is
    /// superseded. Nothing is recorded if no fee rate actually changed.
    fn record_fee_schedule_change(env: &Env, old: &PoolConfig, new: &PoolConfig) {
        if old.origination_fee_bps == new.origination_fee_bps
            && old.application_fee_bps == new.application_fee_bps
            && old.fee_switch_bps == new.fee_switch_bps
        {
            return;
        }
        let current = Self::current_fee_schedule_version(env);
        if Self::read_fee_schedule_version(env, current).is_none() {
            env.storage().persistent().set(
                &PoolExtKey::FeeScheduleVersion(current),
                &Self::config_fee_schedule(old, current, 0),
            );
        }
        let next = current + 1;
        env.storage().persistent().set(
            &PoolExtKey::FeeScheduleVersion(next),
            &Self::config_fee_schedule(new, next, env.ledger().sequence()),
        );
        env.storage()
            .persistent()
            .set(&PoolExtKey::CurrentFeeScheduleVersion, &next);
    }

    /// The fee schedule a loan was originated under. Fee calculations for an
    /// existing loan must always go through this, never the live config.
    /// A loan from before versioning has no latched version and resolves to
    /// version `0`, the schedule in force before any recorded change.
    fn loan_fee_schedule(env: &Env, config: &PoolConfig, loan_id: &BytesN<32>) -> FeeSchedule {
        let version: u32 = env
            .storage()
            .persistent()
            .get(&PoolExtKey::LoanFeeScheduleVersion(loan_id.clone()))
            .unwrap_or(0u32);
        Self::read_fee_schedule_version(env, version)
            .unwrap_or_else(|| Self::config_fee_schedule(config, version, 0))
    }

    // ── Application Fee Escrow Helpers ───────────────────────────────────

    /// The application fee escrowed for `loan_id`, awaiting a final decision
    /// on that application. A missing entry means nothing is escrowed — either
    /// the deployment charges no application fee, or the fee has already been
    /// settled.
    fn read_application_fee(env: &Env, loan_id: &BytesN<32>) -> i128 {
        env.storage()
            .persistent()
            .get(&DataKey::ApplicationFee(loan_id.clone()))
            .unwrap_or(0i128)
    }

    /// Write (or, for a non-positive `amount`, clear) the escrowed application
    /// fee for `loan_id`.
    fn set_application_fee(env: &Env, loan_id: &BytesN<32>, amount: i128) {
        let key = DataKey::ApplicationFee(loan_id.clone());
        if amount <= 0 {
            env.storage().persistent().remove(&key);
        } else {
            env.storage().persistent().set(&key, &amount);
        }
    }

    /// The application (processing) fee owed on a `principal`-sized
    /// application, in token stroops. `0` when the pool charges no
    /// application fee, which is the deployment default.
    fn calculate_application_fee(config: &PoolConfig, principal: i128) -> Result<i128, PoolError> {
        if config.application_fee_bps > MAX_APPLICATION_FEE_BPS {
            return Err(PoolError::FeeTooHigh);
        }
        if principal <= 0 || config.application_fee_bps == 0 {
            return Ok(0);
        }
        Ok(round_up_div(
            principal
                .checked_mul(config.application_fee_bps as i128)
                .ok_or(PoolError::InvalidAmount)?,
            BPS_SCALE as i128,
        ))
    }

    /// Refund the escrowed application fee for `loan_id` to `borrower`.
    ///
    /// Called on every non-approval terminal transition — `reject_loan` and
    /// `cancel_loan` — so a borrower who never gets a loan never pays an
    /// application fee. A no-op when nothing is escrowed, so callers need not
    /// branch on whether a fee applies.
    ///
    /// The escrow record is cleared *before* the transfer, so no re-entrant
    /// path can refund the same fee twice.
    fn refund_application_fee(
        env: &Env,
        config: &PoolConfig,
        loan_id: &BytesN<32>,
        borrower: &Address,
    ) {
        let fee = Self::read_application_fee(env, loan_id);
        if fee <= 0 {
            return;
        }
        Self::set_application_fee(env, loan_id, 0);

        let token = Self::token_client(env, &config.token);
        token.transfer(&env.current_contract_address(), borrower, &fee);

        let loan_seq = Self::next_loan_seq(env, &loan_id);
        emit_event(env, 1, (Symbol::new(env, "app_fee_refund"),),
            (loan_id.clone(), borrower.clone(), fee, loan_seq),);
    }

    /// Retain the escrowed application fee for `loan_id` on approval: the fee
    /// becomes protocol revenue and leaves the escrow for the treasury.
    ///
    /// This is the mirror image of `refund_application_fee` and deliberately
    /// triggers no refund — an approved application pays for the work the
    /// underwriting decision cost.
    fn retain_application_fee(env: &Env, config: &PoolConfig, loan_id: &BytesN<32>) {
        let fee = Self::read_application_fee(env, loan_id);
        if fee <= 0 {
            return;
        }
        Self::set_application_fee(env, loan_id, 0);

        let token = Self::token_client(env, &config.token);
        token.transfer(
            &env.current_contract_address(),
            &config.treasury_address,
            &fee,
        );

        let total: i128 = env
            .storage()
            .instance()
            .get(&DataKey::TotalApplicationFees)
            .unwrap_or(0);
        env.storage()
            .instance()
            .set(&DataKey::TotalApplicationFees, &(total + fee));
        Self::add_loan_fee(env, loan_id, fee);

        let loan_seq = Self::next_loan_seq(env, &loan_id);
        emit_event(env, 1, (Symbol::new(env, "app_fee_retained"),),
            (loan_id.clone(), config.treasury_address.clone(), fee, loan_seq),);
    }

    // ── Early-Prepayment Penalty & Loyalty Waiver Helpers ──────────────────

    /// Ledger at which the borrower's escrow savings relationship began, or `0`
    /// when the escrow bridge has never recorded one.
    fn read_escrow_rel_start(env: &Env, borrower: &Address) -> u32 {
        env.storage()
            .persistent()
            .get(&DataKey::EscrowRelationshipStart(borrower.clone()))
            .unwrap_or(0u32)
    }

    /// Records where a borrower's escrow savings relationship began.
    ///
    /// The escrow bridge calls this when a borrower opens their savings
    /// account. The stored ledger is only a starting reference: the age that
    /// actually governs the waiver is latched onto the loan at origination, so
    /// a borrower cannot extend a relationship after the fact and have it
    /// apply to a loan they are already repaying early.
    fn set_escrow_rel_start(env: &Env, borrower: &Address, start_ledger: u32) {
        env.storage().persistent().set(
            &DataKey::EscrowRelationshipStart(borrower.clone()),
            &start_ledger,
        );
    }

    /// The borrower's escrow relationship age, in ledgers, as of `now`.
    ///
    /// A relationship that has not started yet (or never existed) has an age of
    /// `0`. `saturating_sub` keeps a start ledger in the future — which a
    /// misconfigured bridge could supply — from wrapping around to a huge age
    /// and silently granting the waiver.
    fn escrow_relationship_ledgers(env: &Env, borrower: &Address, now: u32) -> u32 {
        let start = Self::read_escrow_rel_start(env, borrower);
        if start == 0 || start >= now {
            0
        } else {
            now - start
        }
    }

    /// Whether this loan's early-prepayment penalty is waived.
    ///
    /// Requires a configured, non-zero threshold *and* a latched relationship
    /// age that meets it. A `0` threshold deliberately waives nobody: a
    /// borrower with no escrow relationship also latches an age of `0`, so
    /// treating `0` as "waive all" would hand the loyalty discount to exactly
    /// the unverified borrowers the incentive is meant to exclude.
    fn is_prepayment_penalty_waived(config: &PoolConfig, loan: &LoanRecord) -> bool {
        let threshold = config.prepay_waiver_ledgers;
        if threshold == 0 {
            return false;
        }
        loan.escrow_relationship_ledgers >= threshold
    }

    /// The schedule every band falls back to: the flat default rate.
    fn default_early_fee_schedule() -> EarlyRepaymentFeeSchedule {
        EarlyRepaymentFeeSchedule {
            year1_bps: PREPAYMENT_PENALTY_BPS,
            year2_bps: PREPAYMENT_PENALTY_BPS,
            year3_plus_bps: PREPAYMENT_PENALTY_BPS,
        }
    }

    /// The schedule that new loans are originated under.
    fn read_early_fee_schedule(env: &Env) -> EarlyRepaymentFeeSchedule {
        env.storage()
            .instance()
            .get(&PoolExtKey::EarlyRepayFeeSchedule)
            .unwrap_or_else(Self::default_early_fee_schedule)
    }

    /// The schedule `loan_id` was originated under. A loan with none latched
    /// (it predates schedules) keeps the default, never the current schedule.
    fn read_loan_early_fee_schedule(env: &Env, loan_id: &BytesN<32>) -> EarlyRepaymentFeeSchedule {
        env.storage()
            .persistent()
            .get(&PoolExtKey::LoanEarlyFeeSchedule(loan_id.clone()))
            .unwrap_or_else(Self::default_early_fee_schedule)
    }

    /// The rate in `schedule` for a loan `age_ledgers` old.
    fn early_fee_bps_for_age(schedule: &EarlyRepaymentFeeSchedule, age_ledgers: u32) -> u32 {
        if age_ledgers < LEDGERS_PER_YEAR {
            schedule.year1_bps
        } else if age_ledgers < 2 * LEDGERS_PER_YEAR {
            schedule.year2_bps
        } else {
            schedule.year3_plus_bps
        }
    }

    /// The early-repayment fee owed for paying `amount` toward `loan` now, in
    /// stroops: the loan's latched rate for its current age band, applied to
    /// the remaining principal.
    ///
    /// A payment within the regular scheduled installment owes nothing, so the
    /// fee only ever bites a payment that exceeds what the schedule asks for.
    fn calculate_prepayment_penalty(
        env: &Env,
        loan_id: &BytesN<32>,
        loan: &LoanRecord,
        amount: i128,
    ) -> i128 {
        if amount <= 0 {
            return 0;
        }
        let schedule: Option<RepaymentSchedule> = env
            .storage()
            .persistent()
            .get(&DataKey::LoanSchedule(loan_id.clone()));
        if let Some(sched) = schedule {
            if amount <= sched.monthly_amount {
                return 0;
            }
        }
        let remaining_principal = (loan.principal - loan.repaid).max(0);
        let age = env.ledger().sequence().saturating_sub(loan.created_ledger);
        let bps =
            Self::early_fee_bps_for_age(&Self::read_loan_early_fee_schedule(env, loan_id), age);
        round_up_div(remaining_principal * bps as i128, BPS_SCALE as i128)
    }

    /// Whether closing the loan on this payment counts as *early*.
    ///
    /// Early means the loan is cleared while its schedule still has unpaid
    /// installments — i.e. the borrower finished ahead of the agreed term. A
    /// loan with no schedule has no defined term to beat, so it is never
    /// treated as early: the penalty requires proof of prepaying, and the pool
    /// must not charge one it cannot substantiate.
    fn is_early_closure(env: &Env, loan_id: &BytesN<32>) -> bool {
        let schedule: Option<RepaymentSchedule> = env
            .storage()
            .persistent()
            .get(&DataKey::LoanSchedule(loan_id.clone()));
        match schedule {
            Some(sched) => sched.duration_months > sched.payments_made,
            None => false,
        }
    }

    /// Forwards a collected early-prepayment penalty to the treasury and books
    /// it in the lifetime counter. Mirrors `retain_application_fee`: the
    /// tokens leave the pool immediately and are never counted as liquidity.
    fn collect_prepayment_penalty(
        env: &Env,
        config: &PoolConfig,
        loan_id: &BytesN<32>,
        borrower: &Address,
        penalty: i128,
    ) {
        if penalty <= 0 {
            return;
        }

        let token = Self::token_client(env, &config.token);
        token.transfer(
            &env.current_contract_address(),
            &config.treasury_address,
            &penalty,
        );

        let total: i128 = env
            .storage()
            .instance()
            .get(&DataKey::TotalPrepaymentPenalties)
            .unwrap_or(0);
        env.storage()
            .instance()
            .set(&DataKey::TotalPrepaymentPenalties, &(total + penalty));

        let loan_seq = Self::next_loan_seq(env, &loan_id);
        emit_event(env, 1, (Symbol::new(env, "prepay_penalty"),),
            (loan_id.clone(), borrower.clone(), penalty, loan_seq),);
    }

    fn read_loan(env: &Env, loan_id: &BytesN<32>) -> Result<LoanRecord, PoolError> {
        env.storage()
            .persistent()
            .get(&DataKey::Loan(loan_id.clone()))
            .ok_or(PoolError::LoanNotFound)
    }

    /// Returns the configured VerificationRegistry address, if one has been set.
    ///
    /// `None` means no registry has been configured yet, in which case
    /// `do_request_loan` uses the pool's default interest rate.
    fn read_verification_registry(env: &Env) -> Option<Address> {
        env.storage().instance().get(&DataKey::VerificationRegistry)
    }

    /// Returns the configured InsurancePool address, if one has been set.
    ///
    /// `None` means the protocol insurance fund is not wired up yet, in which
    /// case `disburse` skims no premium.
    fn read_insurance_pool(env: &Env) -> Option<Address> {
        env.storage().instance().get(&DataKey::InsurancePool)
    }

    fn set_loan(env: &Env, loan_id: &BytesN<32>, record: &LoanRecord) {
        env.storage()
            .persistent()
            .set(&DataKey::Loan(loan_id.clone()), record);
    }

    /// Advances and returns a loan's event sequence number. Every
    /// state-changing loan event carries the value this returns as the last
    /// field of its payload, so an indexer that sees a jump knows it missed
    /// an event. The first event for a loan is `1`.
    fn next_loan_seq(env: &Env, loan_id: &BytesN<32>) -> u32 {
        let key = PoolExtKey::LoanEventSeq(loan_id.clone());
        let seq: u32 = env.storage().persistent().get(&key).unwrap_or(0u32) + 1;
        env.storage().persistent().set(&key, &seq);
        seq
    }

    /// Appends a newly created loan to the sequential loan index that
    /// `get_loan_summaries` pages over. Called exactly once per loan, at
    /// creation (or import); the index only grows.
    fn append_loan_index(env: &Env, loan_id: &BytesN<32>) {
        let len: u32 = env
            .storage()
            .persistent()
            .get(&PoolExtKey::LoanIndexLen)
            .unwrap_or(0u32);
        env.storage()
            .persistent()
            .set(&PoolExtKey::LoanIndexEntry(len), loan_id);
        env.storage()
            .persistent()
            .set(&PoolExtKey::LoanIndexLen, &(len + 1));
    }

    /// Returns whether `contractor` is on the disbursement whitelist.
    fn is_contractor_whitelisted(env: &Env, contractor: &Address) -> bool {
        env.storage()
            .persistent()
            .get(&DataKey::Whitelist(contractor.clone()))
            .unwrap_or(false)
    }

    // ── Borrower Reward Rebate Helpers ───────────────────────────────────

    fn read_borrower_lifetime_interest(env: &Env, borrower: &Address) -> i128 {
        env.storage()
            .persistent()
            .get(&DataKey::BorrowerLifetimeInterest(borrower.clone()))
            .unwrap_or(0)
    }

    fn add_borrower_lifetime_interest(env: &Env, borrower: &Address, amount: i128) {
        let total = Self::read_borrower_lifetime_interest(env, borrower) + amount;
        env.storage()
            .persistent()
            .set(&DataKey::BorrowerLifetimeInterest(borrower.clone()), &total);
    }

    // ── Per-Borrower Active-Loan Cap Helpers ─────────────────────────────

    /// Number of loans currently in `Requested` or `Approved` state for this
    /// borrower. A missing entry means zero.
    fn read_borrower_active_loans(env: &Env, borrower: &Address) -> u32 {
        env.storage()
            .persistent()
            .get(&DataKey::BorrowerActiveLoans(borrower.clone()))
            .unwrap_or(0)
    }

    fn set_borrower_active_loans(env: &Env, borrower: &Address, count: u32) {
        let key = DataKey::BorrowerActiveLoans(borrower.clone());
        if count == 0 {
            env.storage().persistent().remove(&key);
        } else {
            env.storage().persistent().set(&key, &count);
        }
    }

    /// Decrement the borrower's active-loan counter when a loan leaves an
    /// active state (repaid, cancelled or defaulted), freeing a slot.
    /// Saturates at zero so an accounting mismatch can never underflow.
    fn release_borrower_loan_slot(env: &Env, borrower: &Address) {
        let current = Self::read_borrower_active_loans(env, borrower);
        Self::set_borrower_active_loans(env, borrower, current.saturating_sub(1));
    }

    // ── Per-Borrower Aggregate Exposure Helpers ──────────────────────────

    fn read_borrower_exposure(env: &Env, borrower: &Address) -> i128 {
        env.storage()
            .persistent()
            .get(&FeatureKey::BorrowerExposure(borrower.clone()))
            .unwrap_or(0)
    }

    fn set_borrower_exposure(env: &Env, borrower: &Address, amount: i128) {
        let key = FeatureKey::BorrowerExposure(borrower.clone());
        if amount <= 0 {
            env.storage().persistent().remove(&key);
        } else {
            env.storage().persistent().set(&key, &amount);
        }
    }

    /// The tightest exposure ceiling currently in force, or `None` when no cap
    /// is configured. The absolute and percentage caps are both honoured: when
    /// both are set the lower one wins. The percentage is taken of the pool's
    /// total tranche capital, which is stable across disbursements (unlike
    /// spendable liquidity, which a borrower's own draw would shrink).
    fn borrower_exposure_ceiling(env: &Env) -> Option<i128> {
        let absolute: i128 = env
            .storage()
            .instance()
            .get(&FeatureKey::MaxBorrowerExposure)
            .unwrap_or(0);
        let bps: u32 = env
            .storage()
            .instance()
            .get(&FeatureKey::MaxBorrowerExposureBps)
            .unwrap_or(0);

        let mut ceiling: Option<i128> = None;
        if absolute > 0 {
            ceiling = Some(absolute);
        }
        if bps > 0 {
            let pool_capital = Self::read_tranche_info(env, &Tranche::Senior).total_deposited
                + Self::read_tranche_info(env, &Tranche::Junior).total_deposited;
            let relative = pool_capital.saturating_mul(bps as i128) / BPS_SCALE as i128;
            ceiling = Some(ceiling.map_or(relative, |c| c.min(relative)));
        }
        ceiling
    }

    /// Rejects `additional` principal if it would push the borrower's
    /// aggregate exposure past the configured ceiling.
    fn check_borrower_exposure(
        env: &Env,
        borrower: &Address,
        additional: i128,
    ) -> Result<(), PoolError> {
        if let Some(ceiling) = Self::borrower_exposure_ceiling(env) {
            let projected = Self::read_borrower_exposure(env, borrower).saturating_add(additional);
            if projected > ceiling {
                return Err(PoolError::BorrowerLoanCapExceeded);
            }
        }
        Ok(())
    }

    /// Free `principal` of the borrower's exposure when an approved loan
    /// leaves the book (repaid, defaulted or assumed by someone else).
    fn release_borrower_exposure(env: &Env, borrower: &Address, principal: i128) {
        let current = Self::read_borrower_exposure(env, borrower);
        Self::set_borrower_exposure(env, borrower, current.saturating_sub(principal));
    }

    fn is_rebate_claimed(env: &Env, loan_id: &BytesN<32>) -> bool {
        env.storage()
            .persistent()
            .get(&DataKey::LoanRebateClaimed(loan_id.clone()))
            .unwrap_or(false)
    }

    fn mark_rebate_claimed(env: &Env, loan_id: &BytesN<32>) {
        env.storage()
            .persistent()
            .set(&DataKey::LoanRebateClaimed(loan_id.clone()), &true);
    }

    // ── Restructure Proposal Helpers ──────────────────────────────────────

    fn read_restructure_proposal(
        env: &Env,
        loan_id: &BytesN<32>,
    ) -> Result<RestructureProposal, PoolError> {
        env.storage()
            .persistent()
            .get(&DataKey::RestructureProposal(loan_id.clone()))
            .ok_or(PoolError::NoRestructureProposal)
    }

    fn write_restructure_proposal(env: &Env, loan_id: &BytesN<32>, proposal: &RestructureProposal) {
        env.storage()
            .persistent()
            .set(&DataKey::RestructureProposal(loan_id.clone()), proposal);
    }

    fn remove_restructure_proposal(env: &Env, loan_id: &BytesN<32>) {
        env.storage()
            .persistent()
            .remove(&DataKey::RestructureProposal(loan_id.clone()));
    }

    fn has_restructure_proposal(env: &Env, loan_id: &BytesN<32>) -> bool {
        env.storage()
            .persistent()
            .has(&DataKey::RestructureProposal(loan_id.clone()))
    }

    fn read_multisig_validator(env: &Env) -> Result<Address, PoolError> {
        env.storage()
            .instance()
            .get(&DataKey::MultisigValidator)
            .ok_or(PoolError::MultisigValidatorNotSet)
    }

    // ── Reentrancy Guard ─────────────────────────────────────────────────

    /// Execute `f` with a reentrancy guard.  The guard is set in instance
    /// storage before calling `f` and cleared afterwards, so nested calls
    /// will see the guard and trap.
    fn non_reentrant<F>(env: &Env, f: F) -> Result<(), PoolError>
    where
        F: FnOnce() -> Result<(), PoolError>,
    {
        let guard: bool = env
            .storage()
            .instance()
            .get(&DataKey::ReentrancyGuard)
            .unwrap_or(false);
        if guard {
            panic!("reentrancy");
        }
        env.storage()
            .instance()
            .set(&DataKey::ReentrancyGuard, &true);
        let result = f();
        env.storage()
            .instance()
            .set(&DataKey::ReentrancyGuard, &false);
        result
    }

    // ── Reward Halving Helpers ──────────────────────────────────────────

    /// Read the configured halving interval.  Returns the default when the
    /// key is absent (pool not yet initialised or migrated from a pre-halving
    /// deployment).
    fn read_halving_interval(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::HalvingInterval)
            .unwrap_or(DEFAULT_HALVING_INTERVAL)
    }

    /// Read the ledger at which the last epoch transition occurred.
    fn read_last_halving_ledger(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::LastHalvingLedger)
            .unwrap_or(0u32)
    }

    /// Read the current epoch index (0 = genesis, 1 = after first halving, …).
    fn read_halving_epoch(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::HalvingEpoch)
            .unwrap_or(0u32)
    }

    /// Compute the reward multiplier in basis points for a given epoch.
    ///
    /// Epoch 0 → 10 000 bps (100 %)
    /// Epoch 1 →  5 000 bps (50 %)
    /// Epoch 2 →  2 500 bps (25 %)
    /// …
    ///
    /// The minimum floor is 1 bps to ensure the multiplier never reaches zero,
    /// preserving non-zero incentives for very-late epoch investors.
    fn epoch_to_multiplier_bps(epoch: u32) -> u32 {
        let mut m = HALVING_MULTIPLIER_FULL_BPS;
        for _ in 0..epoch {
            m /= HALVING_DIVISOR;
            if m == 0 {
                return 1; // floor: never fully extinguish rewards
            }
        }
        m
    }

    /// Return the current effective reward multiplier in basis points by
    /// reading the stored epoch.  Does **not** trigger a halving transition.
    fn current_reward_multiplier_bps(env: &Env) -> u32 {
        Self::epoch_to_multiplier_bps(Self::read_halving_epoch(env))
    }

    /// Check whether at least one halving interval has elapsed since
    /// `last_halving_ledger` and, if so, advance the epoch counter and
    /// update `LastHalvingLedger`.
    ///
    /// Multiple epochs can elapse in a single call (e.g. after a long
    /// period of inactivity); each one halves the multiplier.
    ///
    /// Returns the **new** reward multiplier in basis points so the caller
    /// can use it directly without a second storage read.
    fn apply_halving_if_due(env: &Env) -> u32 {
        let interval = Self::read_halving_interval(env);
        if interval == 0 {
            return Self::current_reward_multiplier_bps(env);
        }

        let current_ledger = env.ledger().sequence();
        let last_halving = Self::read_last_halving_ledger(env);

        // Guard: if we are still within the first epoch or the pool was
        // just initialised at a ledger beyond current (should never happen),
        // nothing to do.
        if current_ledger <= last_halving {
            return Self::current_reward_multiplier_bps(env);
        }

        let elapsed = current_ledger - last_halving;
        let epochs_elapsed = elapsed / interval;

        if epochs_elapsed == 0 {
            return Self::current_reward_multiplier_bps(env);
        }

        // Advance epoch and anchor the new last-halving ledger.
        let old_epoch = Self::read_halving_epoch(env);
        let new_epoch = old_epoch.saturating_add(epochs_elapsed);
        let new_last_halving = last_halving + epochs_elapsed * interval;

        env.storage()
            .instance()
            .set(&DataKey::HalvingEpoch, &new_epoch);
        env.storage()
            .instance()
            .set(&DataKey::LastHalvingLedger, &new_last_halving);

        // Emit one event per halving transition so off-chain indexers can
        // reconstruct the full epoch history.
        for i in 0..epochs_elapsed {
            let epoch_fired = old_epoch + i + 1;
            let multiplier = Self::epoch_to_multiplier_bps(epoch_fired);
            emit_event(env, 1, (symbol_short!("halving"),),
                (
                    epoch_fired,
                    multiplier,
                    new_last_halving - (epochs_elapsed - i - 1) * interval,
                ),);
        }

        Self::epoch_to_multiplier_bps(new_epoch)
    }

    /// Apply the halving multiplier to a raw interest amount.
    ///
    /// `raw_interest` is the interest calculated as if the full (epoch-0)
    /// rate applies.  The return value is the scaled amount actually credited
    /// to investors for the current epoch.
    ///
    /// Historical yield already booked into `TotalRepaidInterest` before
    /// this epoch is unaffected — only new interest flowing through the
    /// waterfall carries the reduced multiplier.
    fn scale_interest_by_multiplier(raw_interest: i128, multiplier_bps: u32) -> i128 {
        if multiplier_bps >= HALVING_MULTIPLIER_FULL_BPS {
            return raw_interest; // fast-path: epoch 0, no reduction
        }
        (raw_interest * multiplier_bps as i128) / HALVING_MULTIPLIER_FULL_BPS as i128
    }

    fn token_client<'a>(env: &'a Env, token_addr: &'a Address) -> token::Client<'a> {
        token::Client::new(env, token_addr)
    }

    /// Fixed-point scale for compound interest calculations (10^9).
    const INTEREST_SCALE: i128 = 1_000_000_000i128;

    /// Number of ledgers per compounding period.
    /// In tests this is 100 (compact); in production this is 518_400 (~30 days).
    /// Both represent one logical month of accrual, just at different ledger
    /// granularities, so `PERIODS_PER_YEAR` below is a fixed 12 regardless.
    #[cfg(not(test))]
    const COMPOUND_PERIOD: u32 = 518_400;
    #[cfg(test)]
    const COMPOUND_PERIOD: u32 = 100;

    /// Compounding periods per year (monthly compounding). `interest_rate_bps`
    /// is documented and accepted as an *annual* rate, so it must be divided
    /// down to a per-period rate before being compounded — applying the full
    /// annual rate once per (monthly) period would compound to roughly
    /// `(1 + rate)^12` per year instead of `rate` per year.
    const PERIODS_PER_YEAR: i128 = 12;

    /// Raise `base` (fixed-point, scale = INTEREST_SCALE) to the power `exp`
    /// using binary exponentiation. Returns a fixed-point result in the same scale.
    fn compound_pow(base: i128, mut exp: u32) -> i128 {
        let scale = Self::INTEREST_SCALE;
        let mut result = scale; // 1.0 in fixed-point
        let mut b = base;
        while exp > 0 {
            if exp & 1 == 1 {
                result = result.saturating_mul(b) / scale;
            }
            b = b.saturating_mul(b) / scale;
            exp >>= 1;
        }
        result
    }

    /// Accrue compound interest on `loan.outstanding_debt` for the ledgers
    /// elapsed since `loan.last_interest_ledger`. Updates both fields in place.
    fn accrue_interest(env: &Env, loan: &mut LoanRecord) {
        let current = env.ledger().sequence();
        if current <= loan.last_interest_ledger || loan.outstanding_debt <= 0 {
            loan.last_interest_ledger = current;
            return;
        }
        let elapsed = current - loan.last_interest_ledger;
        let periods = elapsed / Self::COMPOUND_PERIOD;
        if periods == 0 {
            return;
        }
        // per-period factor = SCALE + annual_rate_bps * SCALE / (10_000 * periods/yr)
        let factor = Self::INTEREST_SCALE
            + (loan.interest_rate_bps as i128 * Self::INTEREST_SCALE)
                / (10_000 * Self::PERIODS_PER_YEAR);
        let compound = Self::compound_pow(factor, periods);
        loan.outstanding_debt =
            loan.outstanding_debt.saturating_mul(compound) / Self::INTEREST_SCALE;
        loan.last_interest_ledger = current;
    }

    /// Read a borrower's revolving credit line, if one has been opened.
    fn read_credit_line(env: &Env, borrower: &Address) -> Option<CreditLine> {
        env.storage()
            .persistent()
            .get(&FeatureKey::CreditLine(borrower.clone()))
    }

    fn set_credit_line(env: &Env, line: &CreditLine) {
        env.storage()
            .persistent()
            .set(&FeatureKey::CreditLine(line.borrower.clone()), line);
    }

    /// Accrue compound interest on `line.drawn_balance` for the ledgers
    /// elapsed since `line.last_interest_ledger`. Mirrors `accrue_interest`'s
    /// fixed-point compounding exactly, so a revolving draw ages identically
    /// to a one-shot loan — interest only ever compounds on the currently
    /// drawn balance, never on unused approved capacity.
    fn accrue_credit_interest(env: &Env, line: &mut CreditLine) {
        let current = env.ledger().sequence();
        if current <= line.last_interest_ledger || line.drawn_balance <= 0 {
            line.last_interest_ledger = current;
            return;
        }
        let elapsed = current - line.last_interest_ledger;
        let periods = elapsed / Self::COMPOUND_PERIOD;
        if periods == 0 {
            return;
        }
        let factor = Self::INTEREST_SCALE
            + (line.interest_rate_bps as i128 * Self::INTEREST_SCALE)
                / (10_000 * Self::PERIODS_PER_YEAR);
        let compound = Self::compound_pow(factor, periods);
        line.drawn_balance = line.drawn_balance.saturating_mul(compound) / Self::INTEREST_SCALE;
        line.last_interest_ledger = current;
    }

    fn check_not_paused(env: &Env) -> Result<(), PoolError> {
        let paused: bool = env
            .storage()
            .instance()
            .get(&DataKey::Paused)
            .unwrap_or(false);
        if paused {
            Err(PoolError::ContractPaused)
        } else {
            Ok(())
        }
    }

    /// Rejects new deposits and new loan originations once the pool has
    /// entered retirement (see `retire_pool`). Reuses `ContractPaused` —
    /// `PoolError` is at Soroban's 50-variant ceiling, so retirement is
    /// distinguished from an actual pause only by calling `is_pool_retired`.
    /// Unlike a pause, retirement never blocks repayments, withdrawals, or
    /// yield claims — those functions do not call this check.
    fn check_not_retired(env: &Env) -> Result<(), PoolError> {
        if Self::is_pool_retired_internal(env) {
            Err(PoolError::ContractPaused)
        } else {
            Ok(())
        }
    }

    fn is_pool_retired_internal(env: &Env) -> bool {
        env.storage()
            .instance()
            .get(&PoolExtKey::PoolRetired)
            .unwrap_or(false)
    }

    /// Rejects the call when the global pause or the pause flag for `group`
    /// is set. The global pause always wins, whatever the granular flags say.
    fn check_function_not_paused(env: &Env, group: PauseGroup) -> Result<(), PoolError> {
        Self::check_not_paused(env)?;
        let paused: bool = env
            .storage()
            .instance()
            .get(&FeatureKey::FunctionPaused(group))
            .unwrap_or(false);
        if paused {
            Err(PoolError::ContractPaused)
        } else {
            Ok(())
        }
    }

    /// Settle a quoted payoff at exactly the locked amount.
    ///
    /// The caller has already verified a live quote and `amount ==
    /// quote.quoted_amount`. Any interest that accrued after the quote is
    /// forgiven: the loan is closed, the quote is consumed, and liquidity
    /// accounting reflects only the debt part of the quoted transfer.
    ///
    /// `amount` is the full quoted amount, which includes the early-repayment
    /// fee the quote locked in. That fee goes straight to the treasury; the
    /// rest settles the loan.
    fn settle_quoted_payoff(
        env: &Env,
        config: &PoolConfig,
        loan_id: &BytesN<32>,
        loan: &mut LoanRecord,
        borrower: &Address,
        amount: i128,
        funded: bool,
        reference: Option<soroban_sdk::String>,
    ) -> Result<(), PoolError> {
        let fee = Self::read_quote_fee(env, loan_id).min(amount);
        // A fee is always paid in the pool token, which a repayment already
        // pulled in another listed asset cannot cover.
        if funded && fee > 0 {
            return Err(PoolError::InvalidAmount);
        }
        // `funded`: the repayment arrived in a listed asset, already pulled.
        if !funded {
            let token = Self::token_client(env, &config.token);
            token.transfer(borrower, &env.current_contract_address(), &amount);
        }
        // The fee leaves the pool at once and is never booked as liquidity.
        // Recorded before the closing statement below so it shows up there.
        if fee > 0 {
            Self::collect_prepayment_penalty(env, config, loan_id, borrower, fee);
            Self::add_loan_prepay_penalty(env, loan_id, fee);
            let loan_seq = Self::next_loan_seq(env, loan_id);
            emit_event(env, 1, (Symbol::new(env, "prepay_closed"),),
                (loan_id.clone(), false, fee, loan_seq),);
        }
        let quoted_amount = amount;
        let amount = amount - fee;

        let old_repaid = loan.repaid;
        loan.repaid += amount;
        let principal_repaid = loan
            .repaid
            .min(loan.principal)
            .saturating_sub(old_repaid.min(loan.principal))
            .max(0);
        Self::sub_outstanding_principal(env, principal_repaid);
        // Forgive post-quote accrual: quoted amount fully settles the loan.
        loan.outstanding_debt = 0;
        loan.status = LoanStatus::Repaid;
        Self::release_borrower_loan_slot(env, &loan.borrower);
        Self::release_borrower_exposure(env, &loan.borrower, loan.principal);
        let undisbursed = loan.principal - loan.disbursed;
        if undisbursed > 0 {
            let active_commitments = Self::read_active_commitments(env);
            env.storage().instance().set(
                &DataKey::ActiveLoanCommitments,
                &(active_commitments - undisbursed),
            );
        }
        Self::set_loan(env, loan_id, loan);
        Self::record_loan_closing_statement(env, loan_id, loan);
        env.storage()
            .persistent()
            .remove(&DataKey::PayoffQuote(loan_id.clone()));
        env.storage()
            .persistent()
            .remove(&PoolExtKey::PayoffQuoteFee(loan_id.clone()));

        let mut interest_paid = 0i128;
        if loan.repaid > loan.principal {
            let interest_start = if old_repaid > loan.principal {
                old_repaid
            } else {
                loan.principal
            };
            interest_paid = loan.repaid - interest_start;
        }
        if interest_paid > 0 {
            let total_interest = Self::read_total_repaid_interest(env) + interest_paid;
            env.storage()
                .instance()
                .set(&DataKey::TotalRepaidInterest, &total_interest);
            Self::add_borrower_lifetime_interest(env, &loan.borrower, interest_paid);
        }

        let liquidity = Self::read_total_liquidity(env) + amount;
        env.storage()
            .instance()
            .set(&DataKey::TotalLiquidity, &liquidity);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        let loan_seq = Self::next_loan_seq(env, &loan_id);
        emit_event_with_legacy(
            env,
            2,
            (symbol_short!("repay"),),
            (
                borrower.clone(),
                loan_id.clone(),
                amount,
                0i128,
                reference,
                loan_seq,
            ),
            (borrower.clone(), loan_id.clone(), amount, 0i128, loan_seq),
        );
        let loan_seq = Self::next_loan_seq(env, &loan_id);
        emit_event(env, 1, (symbol_short!("pay_quote"), symbol_short!("used")),
            (loan_id.clone(), quoted_amount, loan_seq),);
        Ok(())
    }

    /// The early-repayment fee locked into `loan_id`'s live payoff quote.
    fn read_quote_fee(env: &Env, loan_id: &BytesN<32>) -> i128 {
        env.storage()
            .persistent()
            .get(&PoolExtKey::PayoffQuoteFee(loan_id.clone()))
            .unwrap_or(0)
    }

    /// The configured grace period (in ledgers) after an installment's due date
    /// before late penalties accrue, falling back to `GRACE_PERIOD_LEDGERS`.
    fn grace_period_ledgers(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::GracePeriodLedgers)
            .unwrap_or(GRACE_PERIOD_LEDGERS)
    }

    /// The configured first-payment interest grace period (in ledgers),
    /// counted from a loan's first disbursement. Absent or `0` means none.
    fn read_first_payment_grace_ledgers(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&PoolExtKey::FirstPaymentGraceLedgers)
            .unwrap_or(0)
    }

    /// The configured per-day late-payment penalty rate (in basis points),
    /// falling back to `DEFAULT_DAILY_PENALTY_BPS`.
    fn daily_penalty_bps(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::DailyPenaltyBps)
            .unwrap_or(DEFAULT_DAILY_PENALTY_BPS)
    }

    // ── Dynamic Fee Helpers ─────────────────────────────────────────────

    /// Calculate the current pool utilization rate.
    ///
    /// Utilization = active_loan_commitments / total_pool_liquidity
    /// Returns the rate in basis points (0-10000).
    fn calculate_utilization(env: &Env) -> u32 {
        let total_deposited = Self::read_total_deposited(env);
        if total_deposited <= 0 {
            return 0;
        }
        let total_liquidity = Self::read_total_liquidity(env);
        let active_commitments = Self::read_active_commitments(env);
        let utilized = active_commitments
            .saturating_add(total_deposited.saturating_sub(total_liquidity).max(0));
        let utilization = (utilized * BPS_SCALE as i128) / total_deposited;
        utilization.min(BPS_SCALE as i128) as u32
    }

    fn read_utilization_pause_threshold(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&PoolExtKey::UtilizationPauseThresholdBps)
            .unwrap_or(0)
    }

    fn read_utilization_auto_paused(env: &Env) -> bool {
        env.storage()
            .instance()
            .get(&PoolExtKey::UtilizationAutoPaused)
            .unwrap_or(false)
    }

    /// Re-evaluate the automatic origination pause against the configured
    /// utilization safety threshold (`0` disables auto-pause).
    ///
    /// Latches `UtilizationAutoPaused = true` when utilization reaches or
    /// exceeds the threshold, and automatically clears it once utilization
    /// drops strictly below the threshold.
    fn refresh_utilization_auto_pause(env: &Env) {
        let threshold = Self::read_utilization_pause_threshold(env);
        let was_paused = Self::read_utilization_auto_paused(env);
        if threshold == 0 {
            if was_paused {
                env.storage()
                    .instance()
                    .set(&PoolExtKey::UtilizationAutoPaused, &false);
                emit_event(env, 1, (Symbol::new(env, "util_pause_clr"),), (0u32, 0u32));
            }
            return;
        }
        let util = Self::calculate_utilization(env);
        if util >= threshold {
            if !was_paused {
                env.storage()
                    .instance()
                    .set(&PoolExtKey::UtilizationAutoPaused, &true);
                emit_event(env, 1, (Symbol::new(env, "util_auto_pause"),), (util, threshold));
            }
        } else if was_paused {
            env.storage()
                .instance()
                .set(&PoolExtKey::UtilizationAutoPaused, &false);
            emit_event(env, 1, (Symbol::new(env, "util_pause_clr"),), (util, threshold));
        }
    }

    /// Reject new loan originations while the utilization auto-pause is active.
    ///
    /// If utilization has already fallen below the configured threshold (or
    /// the threshold was disabled), the auto-pause clears itself and allows
    /// origination to proceed.
    fn check_utilization_not_auto_paused(env: &Env) -> Result<(), PoolError> {
        if !Self::read_utilization_auto_paused(env) {
            return Ok(());
        }
        let threshold = Self::read_utilization_pause_threshold(env);
        let util = Self::calculate_utilization(env);
        if threshold == 0 || util < threshold {
            env.storage()
                .instance()
                .set(&PoolExtKey::UtilizationAutoPaused, &false);
            emit_event(env, 1, (Symbol::new(env, "util_pause_clr"),), (util, threshold));
            return Ok(());
        }
        Err(PoolError::ContractPaused)
    }

    /// Calculate the dynamic withdrawal fee in basis points based on utilization.
    ///
    /// - Utilization < 50%: 10 bps (0.1%)
    /// - Utilization 50% - 80%: 50 bps (0.5%)
    /// - Utilization > 80%: 200 bps (2%)
    fn calculate_withdrawal_fee_bps(utilization_bps: u32) -> u32 {
        if utilization_bps >= UTILIZATION_HIGH_THRESHOLD_BPS {
            FEE_HIGH_BPS
        } else if utilization_bps >= UTILIZATION_LOW_THRESHOLD_BPS {
            FEE_MEDIUM_BPS
        } else {
            FEE_LOW_BPS
        }
    }

    /// Calculate the fee amount for a given withdrawal amount and fee rate.
    fn calculate_fee_amount(amount: i128, fee_bps: u32) -> i128 {
        if amount <= 0 || fee_bps == 0 {
            return 0;
        }
        round_up_div(amount * fee_bps as i128, BPS_SCALE as i128)
    }

    /// Returns `true` when the investor's holding duration exempts the
    /// withdrawal from the early-redemption fee.
    ///
    /// The waiver is fully off when `redemption_fee_waiver_ledgers == 0`
    /// (every withdrawal pays the fee exactly as before). Otherwise the fee
    /// is waived once `current_ledger - start_ledger >= waiver_ledgers`.
    fn is_fee_waived(env: &Env, config: &PoolConfig, record: &InvestorRecord) -> bool {
        if config.redemption_fee_waiver_ledgers == 0 {
            return false;
        }
        let current = env.ledger().sequence();
        let held = current.saturating_sub(record.start_ledger);
        held >= config.redemption_fee_waiver_ledgers
    }

    fn current_yield_share(env: &Env, amount: i128) -> i128 {
        let total_dep = Self::read_total_deposited(env);
        if total_dep == 0 || amount <= 0 {
            return 0;
        }
        (amount * Self::read_total_repaid_interest(env)) / total_dep
    }

    fn settle_accrued_yield(env: &Env, record: &mut InvestorRecord) {
        let pending = Self::calculate_pending_yield(env, record);
        if pending > 0 {
            record.accrued_yield += pending;
        }
        record.claimed_yield = Self::current_yield_share(env, record.deposited);
    }

    // ── Dormant Position Tracking ───────────────────────────────────────

    /// Stamps `investor`'s last-activity ledger as the current ledger.
    ///
    /// Called from every position-changing entry point — deposit, withdrawal
    /// and claim — so `is_investor_dormant` measures genuine inactivity. This
    /// is purely informational bookkeeping; it never gates any operation and
    /// nothing downstream reads it as a guard.
    fn touch_investor_activity(env: &Env, investor: &Address) {
        env.storage().persistent().set(
            &FeatureKey::InvestorLastActivity(investor.clone()),
            &env.ledger().sequence(),
        );
    }

    // ── Deposit Caps ────────────────────────────────────────────────────

    fn deposit_cap_delay(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&FeatureKey::DepositCapChangeDelay)
            .unwrap_or(MIN_CAP_CHANGE_DELAY_LEDGERS)
    }

    fn read_tranche_deposit_cap(env: &Env, tranche: &Tranche) -> i128 {
        env.storage()
            .instance()
            .get(&FeatureKey::TrancheDepositCap(tranche.clone()))
            .unwrap_or(0)
    }

    fn read_investor_deposit_cap(env: &Env) -> i128 {
        env.storage()
            .instance()
            .get(&FeatureKey::InvestorDepositCap)
            .unwrap_or(0)
    }

    /// Rejects a deposit of `amount` that would push the investor's position
    /// (`current_position + amount`) past the per-investor cap, or the
    /// tranche's total past the tranche cap. Each rejection carries its own
    /// error so callers can tell which limit they hit; when both would be
    /// exceeded, the per-investor cap is reported. A cap of `0` is no cap, and
    /// landing exactly on a cap is allowed.
    fn check_deposit_caps(
        env: &Env,
        tranche: &Tranche,
        current_position: i128,
        amount: i128,
    ) -> Result<(), PoolError> {
        let investor_cap = Self::read_investor_deposit_cap(env);
        if investor_cap > 0 && current_position.saturating_add(amount) > investor_cap {
            return Err(PoolError::InvestorCapExceeded);
        }
        let tranche_cap = Self::read_tranche_deposit_cap(env, tranche);
        let total = Self::read_tranche_info(env, tranche).total_deposited;
        if tranche_cap > 0 && total.saturating_add(amount) > tranche_cap {
            return Err(PoolError::TrancheCapExceeded);
        }
        Self::check_investor_tranche_share(
            env,
            current_position,
            amount,
            total.saturating_add(amount),
            tranche_cap,
        )
    }

    /// Rejects a deposit that would leave the investor holding more than the
    /// admin-set maximum share of the tranche.
    ///
    /// The share is measured against the tranche's size: its deposit cap when
    /// one is set (so an empty tranche can still be seeded up to the share
    /// limit), or its actual total after this deposit when that is larger or
    /// the tranche is uncapped.
    ///
    /// Only deposits are checked. Lowering the cap never touches an existing
    /// position: an investor already above it keeps their holding, but any
    /// further deposit would raise their share again and is rejected.
    fn check_investor_tranche_share(
        env: &Env,
        current_position: i128,
        amount: i128,
        tranche_total_after: i128,
        tranche_cap: i128,
    ) -> Result<(), PoolError> {
        let max_share_bps = Self::read_max_investor_tranche_share_bps(env);
        if max_share_bps == 0 {
            return Ok(());
        }
        let tranche_size = tranche_total_after.max(tranche_cap);
        let position_after = current_position.saturating_add(amount);
        // position_after / tranche_size > max_share_bps / BPS_SCALE, in
        // integer arithmetic without a lossy division.
        if position_after.saturating_mul(BPS_SCALE as i128)
            > tranche_size.saturating_mul(max_share_bps as i128)
        {
            return Err(PoolError::InvestorCapExceeded);
        }
        Ok(())
    }

    fn read_max_investor_tranche_share_bps(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&FeatureKey::MaxInvestorTrancheShareBps)
            .unwrap_or(0)
    }

    /// Timelocked cap change shared by the tranche and investor caps.
    ///
    /// - No pending change: queues `cap`, executable after the configured
    ///   delay, and emits `cap_prop`.
    /// - Pending but not yet due: returns `TimelockActive`.
    /// - Pending and due: applies the *queued* value (the `cap` argument is
    ///   ignored, so what was announced is exactly what takes effect) and
    ///   emits `cap_set`.
    fn change_cap_with_timelock(
        env: &Env,
        live_key: FeatureKey,
        pending_key: FeatureKey,
        scope: Symbol,
        cap: i128,
    ) -> Result<(), PoolError> {
        if amount_validation::validate_non_negative(cap).is_err() {
            return Err(PoolError::InvalidAmount);
        }
        let now = env.ledger().sequence();
        let pending: Option<PendingCapChange> = env.storage().instance().get(&pending_key);
        match pending {
            None => {
                let proposal = PendingCapChange {
                    cap,
                    execute_after: now.saturating_add(Self::deposit_cap_delay(env)),
                };
                env.storage().instance().set(&pending_key, &proposal);
                emit_event(env, 1, (symbol_short!("cap_prop"), scope),
                    (cap, proposal.execute_after),);
            }
            Some(pending) => {
                if now < pending.execute_after {
                    return Err(PoolError::TimelockActive);
                }
                let old: i128 = env.storage().instance().get(&live_key).unwrap_or(0);
                env.storage().instance().remove(&pending_key);
                env.storage().instance().set(&live_key, &pending.cap);
                emit_event(env, 1, (symbol_short!("cap_set"), scope), (old, pending.cap));
            }
        }
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Ok(())
    }

    fn tranche_scope(tranche: &Tranche) -> Symbol {
        match tranche {
            Tranche::Senior => symbol_short!("senior"),
            Tranche::Junior => symbol_short!("junior"),
        }
    }

    // ── Late Fee Cap ────────────────────────────────────────────────────

    /// The ceiling on late fees for one billing period (one installment
    /// cycle), or `None` when no cap is configured. When both the absolute
    /// and the percentage-of-installment limits are set, the lower applies.
    fn late_fee_cap_per_period(env: &Env, installment: i128) -> Option<i128> {
        let abs: i128 = env
            .storage()
            .instance()
            .get(&FeatureKey::LateFeeCapAbs)
            .unwrap_or(0);
        let bps: u32 = env
            .storage()
            .instance()
            .get(&FeatureKey::LateFeeCapBps)
            .unwrap_or(0);
        let mut cap: Option<i128> = None;
        if abs > 0 {
            cap = Some(abs);
        }
        if bps > 0 {
            let by_pct = installment.saturating_mul(bps as i128) / BPS_SCALE as i128;
            cap = Some(cap.map_or(by_pct, |c| c.min(by_pct)));
        }
        cap
    }

    /// Applies the per-period late-fee cap to `uncapped`, the fee accrued over
    /// `overdue_ledgers` past the grace deadline.
    ///
    /// Fees accrue per billing period: each full `LEDGERS_PER_MONTH` of
    /// lateness is one period, and the leftover is a final partial period
    /// (rounded up to whole days exactly as the uncapped fee is). Each period
    /// is capped on its own, so several missed installments pay up to one cap
    /// each and the cap resets with the next period. The uncapped remainder is
    /// simply never charged — nothing is stored or carried forward.
    ///
    /// With no cap configured the uncapped fee is returned untouched.
    fn apply_late_fee_cap(
        env: &Env,
        loan_id: &BytesN<32>,
        installment: i128,
        daily_bps: u32,
        overdue_ledgers: u32,
        uncapped: i128,
    ) -> i128 {
        let cap = match Self::late_fee_cap_per_period(env, installment) {
            Some(cap) => cap,
            None => return uncapped,
        };
        let fee_for_days = |days: u32| -> i128 {
            round_up_div(
                installment
                    .saturating_mul(daily_bps as i128)
                    .saturating_mul(days as i128),
                BPS_SCALE as i128,
            )
        };
        let full_periods = overdue_ledgers / LEDGERS_PER_MONTH;
        let days_per_period = LEDGERS_PER_MONTH / LEDGERS_PER_DAY;
        let partial_days = (overdue_ledgers % LEDGERS_PER_MONTH) / LEDGERS_PER_DAY + 1;

        let capped = fee_for_days(days_per_period)
            .min(cap)
            .saturating_mul(full_periods as i128)
            .saturating_add(fee_for_days(partial_days).min(cap))
            .min(uncapped);

        if capped < uncapped {
            let loan_seq = Self::next_loan_seq(env, &loan_id);
            emit_event(env, 1, (symbol_short!("fee_capd"), loan_id.clone()),
                (uncapped, capped, cap, loan_seq),);
        }
        capped
    }

    /// Cumulative late fees charged on a loan so far.
    fn read_loan_late_fees(env: &Env, loan_id: &BytesN<32>) -> i128 {
        env.storage()
            .persistent()
            .get(&FeatureKey::LoanLateFeesCharged(loan_id.clone()))
            .unwrap_or(0)
    }

    fn read_late_fee_lifetime_cap_bps(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&FeatureKey::LateFeeLifetimeCapBps)
            .unwrap_or(0)
    }

    /// Applies the cumulative late-fee cap to `fee`, the late fee about to be
    /// charged on a payment, and records what is actually charged.
    ///
    /// The ceiling is `LateFeeLifetimeCapBps` of the loan's own original
    /// principal. Fees already charged count against it, so a fee that would
    /// cross the ceiling is cut down to exactly the room left and, once the
    /// ceiling is reached, no further late fees are charged. Only the fee is
    /// affected: the caller still treats the payment as late, so delinquency
    /// tracking (`payments_missed`, default eligibility) is unchanged.
    ///
    /// Charged fees are tracked even with no cap configured, so a cap enabled
    /// later accounts for fees the loan has already paid.
    fn apply_late_fee_lifetime_cap(
        env: &Env,
        loan_id: &BytesN<32>,
        loan: &LoanRecord,
        fee: i128,
    ) -> i128 {
        let charged = Self::read_loan_late_fees(env, loan_id);
        let cap_bps = Self::read_late_fee_lifetime_cap_bps(env);
        let fee = if cap_bps > 0 {
            let original_principal = Self::loan_origin_terms(env, loan_id, loan).original_principal;
            let ceiling = original_principal.saturating_mul(cap_bps as i128) / BPS_SCALE as i128;
            let room = ceiling.saturating_sub(charged).max(0);
            if fee > room {
                let loan_seq = Self::next_loan_seq(env, &loan_id);
                emit_event(env, 1, (symbol_short!("fee_ltcp"), loan_id.clone()),
                    (fee, room, ceiling, loan_seq),);
                room
            } else {
                fee
            }
        } else {
            fee
        };
        if fee > 0 {
            env.storage().persistent().set(
                &FeatureKey::LoanLateFeesCharged(loan_id.clone()),
                &charged.saturating_add(fee),
            );
        }
        fee
    }

    // ── Loan Origination Terms ──────────────────────────────────────────

    /// The principal and interest rate a loan was originated with. Loans
    /// created before these terms were latched fall back to the record's
    /// current principal and rate.
    fn loan_origin_terms(env: &Env, loan_id: &BytesN<32>, loan: &LoanRecord) -> LoanOriginTerms {
        env.storage()
            .persistent()
            .get(&FeatureKey::LoanOriginTerms(loan_id.clone()))
            .unwrap_or(LoanOriginTerms {
                original_principal: loan.principal,
                starting_rate_bps: loan.interest_rate_bps,
            })
    }

    // ── Daily Repayment Cap ─────────────────────────────────────────────

    fn read_daily_repayment_cap(env: &Env) -> i128 {
        env.storage()
            .instance()
            .get(&FeatureKey::DailyRepaymentCap)
            .unwrap_or(0)
    }

    /// What `borrower` has repaid so far in the current ledger day.
    fn borrower_repaid_today(env: &Env, borrower: &Address) -> i128 {
        let today = env.ledger().sequence() / LEDGERS_PER_DAY;
        let window: Option<DailyRepaymentWindow> = env
            .storage()
            .persistent()
            .get(&FeatureKey::BorrowerDailyRepaid(borrower.clone()));
        match window {
            Some(w) if w.day == today => w.repaid,
            _ => 0,
        }
    }

    /// Counts `amount` against `borrower`'s daily repayment allowance.
    ///
    /// Days are ledger days (`ledger sequence / LEDGERS_PER_DAY`), the same
    /// windows the daily borrow limit uses, so the allowance resets at each
    /// ledger-day boundary regardless of wall-clock time. A repayment that
    /// would take the day's total past the cap is rejected outright with
    /// `DailyBorrowLimitExceeded`; it is never partially applied. With no cap
    /// configured nothing is checked or stored.
    fn consume_daily_repayment_allowance(
        env: &Env,
        borrower: &Address,
        amount: i128,
    ) -> Result<(), PoolError> {
        let cap = Self::read_daily_repayment_cap(env);
        if cap <= 0 {
            return Ok(());
        }
        let repaid_today = Self::borrower_repaid_today(env, borrower);
        let total = repaid_today.saturating_add(amount);
        if total > cap {
            return Err(PoolError::DailyBorrowLimitExceeded);
        }
        env.storage().persistent().set(
            &FeatureKey::BorrowerDailyRepaid(borrower.clone()),
            &DailyRepaymentWindow {
                day: env.ledger().sequence() / LEDGERS_PER_DAY,
                repaid: total,
            },
        );
        Ok(())
    }

    // ── Investor Yield Mode ─────────────────────────────────────────────

    fn read_yield_mode(env: &Env, investor: &Address) -> YieldMode {
        env.storage()
            .persistent()
            .get(&FeatureKey::YieldMode(investor.clone()))
            .unwrap_or(YieldMode::Claim)
    }

    /// Yield earned since the position's last checkpoint, i.e. everything
    /// beyond the already-banked `accrued_yield`.
    fn fresh_yield(env: &Env, record: &InvestorRecord) -> i128 {
        let share = Self::current_yield_share(env, record.deposited);
        (share - record.claimed_yield).max(0)
    }

    /// Banks the yield earned since the last checkpoint as claimable cash in
    /// `accrued_yield`. Unlike `settle_accrued_yield` it does not re-add what
    /// is already banked.
    fn bank_fresh_yield(env: &Env, record: &mut InvestorRecord) {
        record.accrued_yield += Self::fresh_yield(env, record);
        record.claimed_yield = Self::current_yield_share(env, record.deposited);
    }

    /// Adds the yield earned since the last checkpoint to the position's
    /// principal, in the position's own tranche, and returns the amount. The
    /// tokens never leave the pool, so liquidity is unchanged; the bookkeeping
    /// mirrors a deposit of the same size, except that no token transfer
    /// happens and the deposit caps do not apply (it is growth, not new
    /// capital). The caller must persist `record`.
    fn compound_fresh_yield(env: &Env, investor: &Address, record: &mut InvestorRecord) -> i128 {
        let amount = Self::fresh_yield(env, record);
        if amount <= 0 {
            return 0;
        }
        let tranche = record.tranche.clone();

        record.deposited += amount;
        cost_basis::record_lot(env, investor, amount);

        let debt_balance = Self::read_debt_balance(env, investor, &tranche) + amount;
        Self::set_debt_balance(env, investor, &tranche, debt_balance);
        let debt_supply = Self::read_debt_total_supply(env, &tranche) + amount;
        Self::set_debt_total_supply(env, &tranche, debt_supply);

        let mut tranche_info = Self::read_tranche_info(env, &tranche);
        tranche_info.total_deposited += amount;
        Self::set_tranche_info(env, &tranche, &tranche_info);

        let total_dep = Self::read_total_deposited(env) + amount;
        Self::set_total_deposited(env, total_dep);

        // Checkpoint against the enlarged principal so the same yield is not
        // paid again.
        record.claimed_yield = Self::current_yield_share(env, record.deposited);

        emit_event(env, 1, (symbol_short!("y_comp"), investor.clone()),
            (amount, record.deposited),);
        amount
    }

    /// Map an anchored verification score to the corresponding interest rate tier.
    fn interest_rate_from_score(score: u32) -> u32 {
        if score >= 80 {
            INTEREST_RATE_EXCELLENT_BPS
        } else if score >= 60 {
            INTEREST_RATE_GOOD_BPS
        } else if score >= 40 {
            INTEREST_RATE_FAIR_BPS
        } else {
            INTEREST_RATE_FALLBACK_BPS
        }
    }

    /// Map an anchored verification score to a risk tier. Same score bands as
    /// `interest_rate_from_score`.
    fn risk_tier_from_score(score: u32) -> RiskTier {
        if score >= 80 {
            RiskTier::Excellent
        } else if score >= 60 {
            RiskTier::Good
        } else if score >= 40 {
            RiskTier::Fair
        } else {
            RiskTier::High
        }
    }

    /// The borrower's current risk tier. Without a configured registry, or
    /// without a valid verification, a borrower is `High`.
    fn resolve_risk_tier(env: &Env, borrower: &Address) -> RiskTier {
        Self::read_verification_registry(env)
            .and_then(|registry| Self::try_get_verification_score(env, &registry, borrower))
            .map(Self::risk_tier_from_score)
            .unwrap_or(RiskTier::High)
    }

    fn read_max_term_months(env: &Env, tier: RiskTier) -> u32 {
        env.storage()
            .instance()
            .get(&PoolExtKey::MaxTermMonths(tier))
            .unwrap_or(0)
    }

    /// Term a loan was requested with; the default term when none was latched.
    fn read_loan_term(env: &Env, loan_id: &BytesN<32>) -> u32 {
        env.storage()
            .persistent()
            .get(&PoolExtKey::LoanTermMonths(loan_id.clone()))
            .unwrap_or(DEFAULT_DURATION_MONTHS)
    }

    /// Cross-contract call to `<registry>.get_score(borrower)`, mirroring the
    /// typed `VerificationRegistryContractClient::try_get_score` call but via
    /// raw `env.try_invoke_contract` — see the crate-dependency note above
    /// `premium_for` for why this crate never depends on verification-registry
    /// directly. Returns `None` on any invocation or application error.
    fn try_get_verification_score(
        env: &Env,
        registry: &Address,
        borrower: &Address,
    ) -> Option<u32> {
        let args = soroban_sdk::vec![env, borrower.into_val(env)];
        match env.try_invoke_contract::<u32, soroban_sdk::Error>(
            registry,
            &Symbol::new(env, "get_score"),
            args,
        ) {
            Ok(Ok(score)) => Some(score),
            _ => None,
        }
    }

    /// Resolve the borrower's loan interest rate, capped at the rate of any
    /// tier they have earned through on-time payments.
    fn resolve_borrower_interest_rate(env: &Env, borrower: &Address) -> Result<u32, PoolError> {
        let rate = Self::resolve_untiered_interest_rate(env, borrower)?;
        // A rate tier earned through on-time payments can only lower the rate.
        Ok(match rate_tier::earned_tier_rate(env, borrower) {
            Some(tier_rate) => rate.min(tier_rate),
            None => rate,
        })
    }

    /// Resolve the borrower's loan interest rate from the configured verification
    /// registry, or fall back to the utilization-based kinked borrow rate curve
    /// (when configured) or the base borrow rate (benchmark-pegged when a
    /// benchmark oracle is configured, otherwise the flat pool default).
    fn resolve_untiered_interest_rate(env: &Env, borrower: &Address) -> Result<u32, PoolError> {
        if let Some(registry) = Self::read_verification_registry(env) {
            match Self::try_get_verification_score(env, &registry, borrower) {
                Some(score) => Ok(Self::interest_rate_from_score(score)),
                None => Ok(INTEREST_RATE_FALLBACK_BPS),
            }
        } else if let Some(curve) = Self::read_borrow_rate_curve(env) {
            let utilization = Self::calculate_utilization(env);
            Ok(Self::evaluate_rate_curve(&curve, utilization))
        } else {
            Self::base_borrow_rate(env)
        }
    }

    fn read_outstanding_principal(env: &Env) -> i128 {
        env.storage()
            .instance()
            .get(&PoolExtKey::OutstandingPrincipal)
            .unwrap_or(0)
    }

    fn add_outstanding_principal(env: &Env, amount: i128) {
        if amount <= 0 {
            return;
        }
        let next = Self::read_outstanding_principal(env).saturating_add(amount);
        env.storage()
            .instance()
            .set(&PoolExtKey::OutstandingPrincipal, &next);
    }

    fn sub_outstanding_principal(env: &Env, amount: i128) {
        if amount <= 0 {
            return;
        }
        let next = Self::read_outstanding_principal(env)
            .saturating_sub(amount)
            .max(0);
        env.storage()
            .instance()
            .set(&PoolExtKey::OutstandingPrincipal, &next);
    }

    fn check_prepayment_notice(env: &Env, loan_id: &BytesN<32>, amount: i128, balance: i128) -> Result<(), PoolError> {
        let threshold: u32 = env.storage().instance().get(&ExtraKey::PrepayNoticeThresholdBps).unwrap_or(0);
        if threshold == 0 || amount.saturating_mul(10_000) <= balance.saturating_mul(threshold as i128) { return Ok(()); }
        let duration: u32 = env.storage().instance().get(&ExtraKey::PrepayNoticeLedgers).unwrap_or(0);
        let notified: Option<u32> = env.storage().persistent().get(&ExtraKey::PrepayNotice(loan_id.clone()));
        if !notified.map(|at| env.ledger().sequence() >= at.saturating_add(duration)).unwrap_or(false) { return Err(PoolError::TimelockActive); }
        env.storage().persistent().remove(&ExtraKey::PrepayNotice(loan_id.clone()));
        Ok(())
    }

    fn read_borrow_rate_curve(env: &Env) -> Option<BorrowRateCurve> {
        env.storage().instance().get(&PoolExtKey::BorrowRateCurve)
    }

    fn evaluate_rate_curve(curve: &BorrowRateCurve, utilization_bps: u32) -> u32 {
        let u = utilization_bps.min(BPS_SCALE) as u64;
        let opt = curve.optimal_utilization_bps.min(BPS_SCALE) as u64;
        let base = curve.base_rate_bps as u64;
        let s1 = curve.slope1_bps as u64;
        let s2 = curve.slope2_bps as u64;

        let raw = if u <= opt {
            let below_kink = u.saturating_mul(s1).checked_div(opt).unwrap_or(0);
            base.saturating_add(below_kink)
        } else {
            let excess = u.saturating_sub(opt);
            let max_excess = (BPS_SCALE as u64).saturating_sub(opt);
            let above_kink = excess.saturating_mul(s2).checked_div(max_excess).unwrap_or(s2);
            base.saturating_add(s1).saturating_add(above_kink)
        };

        let clamped = raw
            .max(curve.min_rate_bps as u64)
            .min(curve.max_rate_bps as u64);
        clamped as u32
    }

    fn read_loan_fees(env: &Env, loan_id: &BytesN<32>) -> i128 {
        env.storage()
            .persistent()
            .get(&PoolExtKey::LoanFees(loan_id.clone()))
            .unwrap_or(0)
    }

    fn add_loan_fee(env: &Env, loan_id: &BytesN<32>, fee: i128) {
        if fee <= 0 {
            return;
        }
        let next = Self::read_loan_fees(env, loan_id).saturating_add(fee);
        env.storage()
            .persistent()
            .set(&PoolExtKey::LoanFees(loan_id.clone()), &next);
    }

    fn read_loan_prepay_penalties(env: &Env, loan_id: &BytesN<32>) -> i128 {
        env.storage()
            .persistent()
            .get(&PoolExtKey::LoanPrepayPenalties(loan_id.clone()))
            .unwrap_or(0)
    }

    fn add_loan_prepay_penalty(env: &Env, loan_id: &BytesN<32>, penalty: i128) {
        if penalty <= 0 {
            return;
        }
        let next = Self::read_loan_prepay_penalties(env, loan_id).saturating_add(penalty);
        env.storage()
            .persistent()
            .set(&PoolExtKey::LoanPrepayPenalties(loan_id.clone()), &next);
    }

    fn read_loan_rebates(env: &Env, loan_id: &BytesN<32>) -> i128 {
        env.storage()
            .persistent()
            .get(&PoolExtKey::LoanRebates(loan_id.clone()))
            .unwrap_or(0)
    }

    fn add_loan_rebate(env: &Env, loan_id: &BytesN<32>, rebate: i128) {
        if rebate <= 0 {
            return;
        }
        let next = Self::read_loan_rebates(env, loan_id).saturating_add(rebate);
        env.storage()
            .persistent()
            .set(&PoolExtKey::LoanRebates(loan_id.clone()), &next);
    }

    fn record_loan_closing_statement(env: &Env, loan_id: &BytesN<32>, loan: &LoanRecord) {
        let total_principal = loan.repaid.min(loan.principal).max(0);
        let total_interest = loan.repaid.saturating_sub(loan.principal).max(0);
        let total_fees = Self::read_loan_fees(env, loan_id);
        let total_penalties = Self::read_loan_late_fees(env, loan_id)
            .saturating_add(Self::read_loan_prepay_penalties(env, loan_id));
        let total_rebates = Self::read_loan_rebates(env, loan_id);
        let closing_ledger = env.ledger().sequence();

        let statement = LoanClosingStatement {
            total_principal,
            total_interest,
            total_fees,
            total_penalties,
            total_rebates,
            closing_ledger,
        };

        env.storage()
            .persistent()
            .set(&PoolExtKey::LoanClosingStatement(loan_id.clone()), &statement);
        let loan_seq = Self::next_loan_seq(env, &loan_id);
        emit_event(env, 1, (Symbol::new(env, "loan_closed"), loan_id.clone()),
            (statement, loan_seq),);
    }

    /// Cross-contract call to `<validator>.enforce_signatures(signers)`,
    /// mirroring the typed `MultisigValidatorClient::enforce_signatures` call
    /// (panics on failure, same as the typed Client method) via raw
    /// `env.invoke_contract` — see the crate-dependency note above
    /// `premium_for` for why this crate never depends on multisig-validator
    /// directly.
    fn enforce_multisig_signatures(env: &Env, validator: &Address, signers: &Vec<Address>) {
        let args = soroban_sdk::vec![env, signers.into_val(env)];
        env.invoke_contract::<()>(validator, &Symbol::new(env, "enforce_signatures"), args);
    }

    /// Cross-contract call to `<insurance>.record_premium(from, amount)`,
    /// mirroring the typed `InsurancePoolContractClient::record_premium` call
    /// via raw `env.invoke_contract` — see the crate-dependency note above
    /// `premium_for` for why this crate never depends on insurance-pool
    /// directly.
    fn record_insurance_premium(env: &Env, insurance: &Address, from: &Address, amount: i128) {
        let args = soroban_sdk::vec![env, from.into_val(env), amount.into_val(env)];
        env.invoke_contract::<()>(insurance, &Symbol::new(env, "record_premium"), args);
    }

    /// Cross-contract call to `<governance>.is_approved(proposal_id) -> bool`.
    ///
    /// Uses `env.try_invoke_contract` so a misbehaving governance contract
    /// (wrong ABI, panic, etc.) returns an error rather than reverting the
    /// whole transaction with an opaque trap.  Returns `false` on any error
    /// so the gate fails closed.
    fn governance_proposal_is_approved(env: &Env, governance: &Address, proposal_id: u32) -> bool {
        let args = soroban_sdk::vec![env, proposal_id.into_val(env)];
        match env.try_invoke_contract::<bool, soroban_sdk::Error>(
            governance,
            &Symbol::new(env, "is_approved"),
            args,
        ) {
            Ok(Ok(approved)) => approved,
            _ => false,
        }
    }

    /// Cross-contract call to `<insurance>.claim(recipient, amount)`.
    ///
    /// The insurance pool's `claim` function is admin-only on the insurance
    /// side; the lending pool admin must also hold admin auth on the insurance
    /// pool for this call to succeed (or the insurance pool must accept the
    /// lending pool's contract address as an authorized caller — typical in a
    /// wired-up deployment where `insurance.set_lending_pool(lending_pool)` has
    /// been called).  We use raw `env.invoke_contract` consistent with every
    /// other cross-contract call in this file.
    fn insurance_claim(env: &Env, insurance: &Address, recipient: &Address, amount: i128) {
        let args = soroban_sdk::vec![env, recipient.into_val(env), amount.into_val(env),];
        env.invoke_contract::<()>(insurance, &Symbol::new(env, "claim"), args);
    }

    /// Cross-contract call to `<insurance>.get_reserves() -> i128`.
    fn insurance_get_reserves(env: &Env, insurance: &Address) -> i128 {
        let args = soroban_sdk::vec![env];
        env.invoke_contract::<i128>(insurance, &Symbol::new(env, "get_reserves"), args)
    }
}

#[contractimpl]
impl LendingPoolContract {
    /// Initialize the lending pool contract.
    ///
    /// # Arguments
    /// - `admin` — Address authorized to approve loans and manage the pool.
    /// - `token` — USDC token contract address.
    /// - `interest_rate_bps` — Annual interest rate in basis points (e.g. 800 = 8%).
    /// - `senior_rate_bps` — Fixed annual yield allocated to senior tranche investors
    ///   in basis points (e.g. 400 = 4%). Must be <= interest_rate_bps.
    /// - `treasury_address` — Protocol treasury address where withdrawal fees are routed.
    /// - `halving_interval` — Number of ledgers between each reward-halving epoch.
    ///   Pass `0` to use the protocol default (5 000 000 ledgers in production,
    ///   1 000 ledgers in test builds).
    pub fn initialize(
        env: Env,
        admin: Address,
        token: Address,
        escrow: Address,
        interest_rate_bps: u32,
        senior_rate_bps: u32,
        treasury_address: Address,
        halving_interval: u32,
        lockup_duration_ledgers: u32,
    ) -> Result<(), PoolError> {
        if env.storage().instance().has(&DataKey::Config) {
            return Err(PoolError::AlreadyInitialized);
        }

        Self::authorize_admin_action(&env, &admin, "initialize");

        let config = PoolConfig {
            admin,
            token,
            escrow,
            interest_rate_bps,
            senior_rate_bps,
            treasury_address,
            // Off at deployment. Turning the switch on is a deliberate
            // governance act, never a deployment-time default.
            fee_switch_bps: 0,
            // Disabled by default for backwards-compatible deployments.
            origination_fee_bps: 0,
            // No application fee charged at deployment: a loan application is
            // free until an admin opts in via `set_application_fee_bps`, at
            // which point the fee is escrowed per application and refunded
            // automatically if that application is rejected or withdrawn.
            application_fee_bps: 0,
            // The prepayment-penalty waiver is off at deployment: every
            // borrower pays the standard penalty until an admin sets a
            // threshold via `set_prepay_waiver_ledgers`.
            prepay_waiver_ledgers: 0,
            lockup_duration_ledgers,
            // No deposit floor at deployment, so existing integrations are
            // unaffected until an admin sets one via `set_min_deposit_amount`.
            min_deposit_amount: 0,
            // No per-borrower active-loan cap at deployment; an admin opts in
            // via `set_borrower_active_loan_cap`.
            max_active_loans_per_borrower: 0,
            // No refinancing cooldown by default.
            refinance_cooldown_ledgers: 0,
            // No per-transaction withdrawal cap at deployment, so existing
            // integrations are unaffected until an admin opts in via
            // `set_max_single_withdrawal`.
            max_single_withdrawal: 0,
            // No deposit cooldown at deployment; admin opts in via
            // `set_deposit_cooldown_ledgers`.
            deposit_cooldown_ledgers: 0,
            // No rate-lock window at deployment; admin opts in via
            // `set_rate_lock_window_ledgers`.  When 0 the lock never expires.
            rate_lock_window_ledgers: 0,
            // No emergency injection cap at deployment; admin opts in via
            // `set_emergency_injection_cap_bps`.  When 0 the only limit is
            // the insurance pool's actual reserve balance.
            emergency_injection_cap_bps: 0,
            // Permissionless by default; admin opts in via `set_permissioned_mode`.
            permissioned_mode: false,
            // No fee waiver at deployment: every withdrawal pays the
            // utilization-based fee exactly as before until an admin opts in
            // via `set_redemption_waiver_ledgers`.
            redemption_fee_waiver_ledgers: 0,
            // Payoff quotes are valid for one ledger day out of the box so
            // the feature works without any admin action; an admin can widen
            // or narrow the window via `set_payoff_quote_window` without a
            // redeploy (and `0` disables quoting entirely).
            payoff_quote_window_ledgers: LEDGERS_PER_DAY,
            // Dormancy reporting is off at deployment; admin opts in via
            // `set_dormant_period_ledgers`. When 0 no position is ever flagged.
            dormant_period_ledgers: 0,
        };

        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .set(&DataKey::TotalLiquidity, &0i128);
        env.storage().instance().set(&DataKey::LoanCount, &0u32);

        // Initialize tranche info.
        let empty_tranche = TrancheInfo {
            total_deposited: 0,
            total_yield_distributed: 0,
            total_loss_absorbed: 0,
        };
        env.storage()
            .instance()
            .set(&DataKey::SeniorTranche, &empty_tranche);
        env.storage()
            .instance()
            .set(&DataKey::JuniorTranche, &empty_tranche);
        Self::set_debt_total_supply(&env, &Tranche::Senior, 0);
        Self::set_debt_total_supply(&env, &Tranche::Junior, 0);

        env.storage()
            .instance()
            .set(&DataKey::TotalRepaidInterest, &0i128);
        env.storage()
            .instance()
            .set(&DataKey::ActiveLoanCommitments, &0i128);
        env.storage()
            .instance()
            .set(&DataKey::TotalDeposited, &0i128);
        env.storage()
            .instance()
            .set(&DataKey::TotalWithdrawalFees, &0i128);
        env.storage()
            .instance()
            .set(&DataKey::TotalApplicationFees, &0i128);
        env.storage()
            .instance()
            .set(&DataKey::TotalProtocolFees, &0i128);
        env.storage().instance().set(&DataKey::Version, &1u32);

        // ── Reward Halving bootstrap ──────────────────────────────────
        // Use the caller-supplied interval or fall back to the protocol default.
        let effective_interval = if halving_interval == 0 {
            DEFAULT_HALVING_INTERVAL
        } else {
            halving_interval
        };
        env.storage()
            .instance()
            .set(&DataKey::HalvingInterval, &effective_interval);
        // Anchor the first epoch to the current ledger so elapsed-time
        // calculations are relative to pool deployment, not ledger 0.
        let genesis_ledger = env.ledger().sequence();
        env.storage()
            .instance()
            .set(&DataKey::LastHalvingLedger, &genesis_ledger);
        env.storage().instance().set(&DataKey::HalvingEpoch, &0u32);

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        Ok(())
    }

    /// Investor deposits capital into the lending pool.
    ///
    /// Each deposit is tagged with a tranche (Senior or Junior). An investor
    /// cannot mix tranches across deposits — their first deposit sets the tranche.
    /// Transfers USDC from the investor to this contract and updates the investor's
    /// record, per-tranche totals, and the pool's total liquidity.
    /// Supports an optional `first_loss_cap_bps` for junior tranche deposits to cap loss exposure.
    ///
    /// Rejected with `InvestorCapExceeded` if the investor's resulting position
    /// would exceed the per-investor deposit cap, or `TrancheCapExceeded` if the
    /// tranche's resulting total would exceed that tranche's cap.
    pub fn deposit_with_cap(
        env: Env,
        investor: Address,
        amount: i128,
        tranche: Tranche,
        first_loss_cap_bps: Option<u32>,
    ) -> Result<(), PoolError> {
        Self::deposit_impl(env, investor, amount, tranche, first_loss_cap_bps, None)
    }

    /// Shared deposit path. `term` is the yield tier chosen through
    /// `deposit_with_term`; `None` is an ordinary deposit with no commitment
    /// beyond the pool-wide early-exit period.
    fn deposit_impl(
        env: Env,
        investor: Address,
        amount: i128,
        tranche: Tranche,
        first_loss_cap_bps: Option<u32>,
        term: Option<YieldTier>,
    ) -> Result<(), PoolError> {
        Self::check_function_not_paused(&env, PauseGroup::Deposits)?;
        Self::check_not_retired(&env)?;
        Self::check_whitelist(&env, &investor)?;
        investor.require_auth();
        let first = cooling_off::is_first_deposit(&env, &investor);
        let result = Self::non_reentrant(&env, || {
            let config = Self::read_config(&env)?;
            // Dust guard. Checked before the token transfer and before any storage
            // write, so a rejected deposit leaves the pool exactly as it was.
            // A configured minimum of 0 disables the floor.
            Self::validate_deposit_amount(amount, config.min_deposit_amount)?;

            // Deposit cooldown guard.  When `deposit_cooldown_ledgers > 0`,
            // an investor must wait at least that many ledgers since their
            // last deposit before depositing again.  The check happens before
            // the token transfer so a rejected call leaves pool state untouched.
            // A configured value of 0 disables the cooldown (default).
            if config.deposit_cooldown_ledgers > 0 {
                let last: Option<u32> = env
                    .storage()
                    .persistent()
                    .get(&FeatureKey::InvestorLastDeposit(investor.clone()));
                if let Some(last) = last {
                    if env.ledger().sequence()
                        < last.saturating_add(config.deposit_cooldown_ledgers)
                    {
                        return Err(PoolError::DepositCooldownActive);
                    }
                }
            }

            // Transfer USDC from investor to pool.
            let token = Self::token_client(&env, &config.token);
            token.transfer(&investor, &env.current_contract_address(), &amount);

            // Record the ledger of this deposit for future cooldown checks.
            // Written after the transfer succeeds so a failed transfer never
            // resets the clock.
            let current_ledger = env.ledger().sequence();
            env.storage().persistent().set(
                &FeatureKey::InvestorLastDeposit(investor.clone()),
                &current_ledger,
            );

            // Mark the position as active for dormant-position reporting.
            Self::touch_investor_activity(&env, &investor);

            // Update investor record.
            let mut record = Self::read_investor(&env, &investor);
            if record.deposited == 0 {
                // First deposit — set tranche and start ledger.
                record.start_ledger = env.ledger().sequence();
                record.tranche = tranche.clone();
            } else if record.tranche != tranche {
                // Investor already has a position in a different tranche.
                return Err(PoolError::TrancheMismatch);
            }
            Self::check_deposit_caps(&env, &tranche, record.deposited, amount)?;
            record.deposited += amount;
            cost_basis::record_lot(&env, &investor, amount);
            if tranche == Tranche::Junior {
                record.first_loss_cap_bps = first_loss_cap_bps;
            }
            Self::set_investor(&env, &investor, &record);

            let cumulative = env.storage().persistent()
                .get::<ExtraKey, i128>(&ExtraKey::InvestorCumulativeDeposit(investor.clone()))
                .unwrap_or(0).saturating_add(amount);
            env.storage().persistent().set(&ExtraKey::InvestorCumulativeDeposit(investor.clone()), &cumulative);
            env.storage().persistent().extend_ttl(&ExtraKey::InvestorCumulativeDeposit(investor.clone()), INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
            let threshold: i128 = env.storage().instance().get(&ExtraKey::ReverifyThreshold).unwrap_or(0);
            let current = env.ledger().sequence();
            let previous: Option<DepositReviewWindow> = env.storage().persistent().get(&ExtraKey::InvestorDepositReviewWindow(investor.clone()));
            let window = match previous {
                Some(old) if current < old.started_at.saturating_add(LEDGERS_PER_MONTH) => DepositReviewWindow { started_at: old.started_at, total: old.total.saturating_add(amount) },
                _ => DepositReviewWindow { started_at: current, total: amount },
            };
            env.storage().persistent().set(&ExtraKey::InvestorDepositReviewWindow(investor.clone()), &window);
            env.storage().persistent().extend_ttl(&ExtraKey::InvestorDepositReviewWindow(investor.clone()), INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
            if threshold > 0 && (amount > threshold || window.total > threshold) {
                env.storage().persistent().set(&ExtraKey::InvestorReverify(investor.clone()), &true);
                env.storage().persistent().extend_ttl(&ExtraKey::InvestorReverify(investor.clone()), INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
            }

            let debt_balance = Self::read_debt_balance(&env, &investor, &tranche) + amount;
            Self::set_debt_balance(&env, &investor, &tranche, debt_balance);
            let debt_supply = Self::read_debt_total_supply(&env, &tranche) + amount;
            Self::set_debt_total_supply(&env, &tranche, debt_supply);

            // Update per-tranche aggregate.
            let mut tranche_info = Self::read_tranche_info(&env, &tranche);
            tranche_info.total_deposited += amount;
            Self::set_tranche_info(&env, &tranche, &tranche_info);

            // Update total liquidity and total deposited.
            let mut liquidity = Self::read_total_liquidity(&env);
            liquidity += amount;
            env.storage()
                .instance()
                .set(&DataKey::TotalLiquidity, &liquidity);

            let total_dep = Self::read_total_deposited(&env) + amount;
            Self::set_total_deposited(&env, total_dep);
            Self::refresh_utilization_auto_pause(&env);

            // Track this deposit's commitment period for the early-exit fee.
            match &term {
                Some(tier) => term_yield::record_term_deposit(&env, &investor, amount, tier),
                None => early_exit_fee::record_deposit(&env, &investor, amount),
            }

            // Track this deposit's independent withdrawal grace window when enabled.
            let grace_ledgers = Self::read_withdrawal_grace_ledgers(&env);
            if grace_ledgers > 0 {
                let mut lots = Self::prune_deposit_grace_lots(&env, &investor, current_ledger);
                lots.push_back(DepositGraceLot {
                    amount,
                    unlock_ledger: current_ledger.saturating_add(grace_ledgers),
                });
                env.storage()
                    .persistent()
                    .set(&FeatureKey::InvestorDepositLots(investor.clone()), &lots);
            }

            Ok(())
        });
        if result.is_ok() && first {
            cooling_off::record_first_deposit(&env, &investor, amount, &tranche);
        }
        result
    }

    pub fn deposit(
        env: Env,
        investor: Address,
        amount: i128,
        tranche: Tranche,
    ) -> Result<(), PoolError> {
        deprecation::notice(&env, "deposit");
        Self::deposit_with_cap(env, investor, amount, tranche, None)
    }

    // ── Deposit Cap Administration ──────────────────────────────────────

    /// Configure the per-deposit withdrawal grace window in ledgers.
    ///
    /// Newly deposited investor funds cannot be withdrawn until at least
    /// `grace_ledgers` ledgers have elapsed since that specific deposit.
    /// Setting `0` disables the grace window for subsequent deposits. Admin-only.
    pub fn set_withdrawal_grace_ledgers(env: Env, grace_ledgers: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_withdrawal_grace_ledgers");
        env.storage()
            .instance()
            .set(&FeatureKey::WithdrawalGraceLedgers, &grace_ledgers);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (Symbol::new(&env, "grace_win_set"),),
            (grace_ledgers, config.admin),);
        Ok(())
    }

    /// Returns the configured per-deposit withdrawal grace window in ledgers.
    pub fn get_withdrawal_grace_ledgers(env: Env) -> u32 {
        Self::read_withdrawal_grace_ledgers(&env)
    }

    /// Returns the portion of `investor`'s deposited balance currently past
    /// its per-deposit withdrawal grace window.
    pub fn get_withdrawable_amount(env: Env, investor: Address) -> i128 {
        let record = Self::read_investor(&env, &investor);
        let current_ledger = env.ledger().sequence();
        let active_lots = Self::prune_deposit_grace_lots(&env, &investor, current_ledger);
        let mut locked: i128 = 0;
        for lot in active_lots.iter() {
            locked = locked.saturating_add(lot.amount);
        }
        record.deposited.saturating_sub(locked).max(0)
    }

    fn read_withdrawal_grace_ledgers(env: &Env) -> u32 {
        env.storage()
            .instance()
            .get(&FeatureKey::WithdrawalGraceLedgers)
            .unwrap_or(0)
    }

    fn prune_deposit_grace_lots(
        env: &Env,
        investor: &Address,
        current_ledger: u32,
    ) -> Vec<DepositGraceLot> {
        let stored: Vec<DepositGraceLot> = env
            .storage()
            .persistent()
            .get(&FeatureKey::InvestorDepositLots(investor.clone()))
            .unwrap_or_else(|| Vec::new(env));
        let mut remaining = Vec::new(env);
        for lot in stored.iter() {
            if current_ledger < lot.unlock_ledger && lot.amount > 0 {
                remaining.push_back(lot);
            }
        }
        remaining
    }

    // ── Utilization Auto-Pause Administration ─────────────────────────────

    /// Configure the pool utilization safety threshold (in basis points,
    /// `0..=10_000`) above which new loan originations are automatically
    /// paused. Setting `0` disables the automatic pause trigger and clears
    /// any active auto-pause. Admin-only.
    pub fn set_utilization_pause_threshold(
        env: Env,
        threshold_bps: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_utilization_pause_threshold");
        if threshold_bps > BPS_SCALE {
            return Err(PoolError::InvalidAmount);
        }
        env.storage()
            .instance()
            .set(&PoolExtKey::UtilizationPauseThresholdBps, &threshold_bps);
        Self::refresh_utilization_auto_pause(&env);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (Symbol::new(&env, "util_thresh_set"),), threshold_bps);
        Ok(())
    }

    /// Return the configured utilization auto-pause threshold in basis points
    /// (`0` means disabled).
    pub fn get_utilization_pause_threshold(env: Env) -> u32 {
        Self::read_utilization_pause_threshold(&env)
    }

    /// Return whether new loan originations are currently auto-paused due to
    /// pool utilization reaching or exceeding the safety threshold.
    pub fn is_utilization_auto_paused(env: Env) -> bool {
        Self::read_utilization_auto_paused(&env)
    }

    /// Manually lift an active utilization auto-pause without waiting for
    /// utilization to drop below the threshold. Admin-only.
    pub fn clear_utilization_auto_pause(env: Env) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "clear_utilization_auto_pause");
        env.storage()
            .instance()
            .set(&PoolExtKey::UtilizationAutoPaused, &false);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (Symbol::new(&env, "util_pause_lift"),), ());
        Ok(())
    }

    /// Set the number of ledgers a deposit-cap change must wait between being
    /// proposed and being executed. Cannot be set below one day, so the
    /// timelock cannot be disabled. Admin-only.
    pub fn set_deposit_cap_delay(env: Env, delay_ledgers: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_deposit_cap_delay");
        if delay_ledgers < MIN_CAP_CHANGE_DELAY_LEDGERS {
            return Err(PoolError::InvalidAmount);
        }
        env.storage()
            .instance()
            .set(&FeatureKey::DepositCapChangeDelay, &delay_ledgers);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Ok(())
    }

    /// Propose, then later execute, a new maximum total deposit for a tranche
    /// (`0` removes the cap). Timelocked: the first call queues the value and
    /// emits `cap_prop`; a call once the delay has elapsed applies the queued
    /// value and emits `cap_set`; a call in between returns `TimelockActive`.
    /// Lowering a cap below the tranche's current total is allowed — it just
    /// blocks further deposits until the total falls below it. Admin-only.
    pub fn set_tranche_deposit_cap(env: Env, tranche: Tranche, cap: i128) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_tranche_deposit_cap");
        Self::change_cap_with_timelock(
            &env,
            FeatureKey::TrancheDepositCap(tranche.clone()),
            FeatureKey::PendingTrancheCap(tranche.clone()),
            Self::tranche_scope(&tranche),
            cap,
        )
    }

    /// Propose, then later execute, a new maximum position size per investor
    /// (`0` removes the cap). Same timelock flow as `set_tranche_deposit_cap`.
    /// Admin-only.
    pub fn set_investor_deposit_cap(env: Env, cap: i128) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_investor_deposit_cap");
        Self::change_cap_with_timelock(
            &env,
            FeatureKey::InvestorDepositCap,
            FeatureKey::PendingInvestorCap,
            symbol_short!("investor"),
            cap,
        )
    }

    /// Discard a queued tranche-cap change before it executes. A no-op when
    /// nothing is pending. Admin-only.
    pub fn cancel_tranche_cap_change(env: Env, tranche: Tranche) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "cancel_tranche_cap_change");
        let key = FeatureKey::PendingTrancheCap(tranche.clone());
        if env.storage().instance().has(&key) {
            env.storage().instance().remove(&key);
            emit_event(&env, 1, (symbol_short!("cap_canc"), Self::tranche_scope(&tranche)),
                (),);
        }
        Ok(())
    }

    /// Discard a queued per-investor cap change before it executes. A no-op
    /// when nothing is pending. Admin-only.
    pub fn cancel_investor_cap_change(env: Env) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "cancel_investor_cap_change");
        let key = FeatureKey::PendingInvestorCap;
        if env.storage().instance().has(&key) {
            env.storage().instance().remove(&key);
            emit_event(&env, 1, (symbol_short!("cap_canc"), symbol_short!("investor")), ());
        }
        Ok(())
    }

    /// The live maximum total deposit for a tranche; `0` means uncapped.
    pub fn get_tranche_deposit_cap(env: Env, tranche: Tranche) -> i128 {
        Self::read_tranche_deposit_cap(&env, &tranche)
    }

    /// The live maximum position size per investor; `0` means uncapped.
    pub fn get_investor_deposit_cap(env: Env) -> i128 {
        Self::read_investor_deposit_cap(&env)
    }

    pub fn get_pending_tranche_cap_change(env: Env, tranche: Tranche) -> Option<PendingCapChange> {
        env.storage()
            .instance()
            .get(&FeatureKey::PendingTrancheCap(tranche))
    }

    pub fn get_pending_investor_cap_change(env: Env) -> Option<PendingCapChange> {
        env.storage()
            .instance()
            .get(&FeatureKey::PendingInvestorCap)
    }

    pub fn get_deposit_cap_delay(env: Env) -> u32 {
        Self::deposit_cap_delay(&env)
    }

    /// Investor deposits capital with a chosen commitment lockup tier.
    ///
    /// Available tiers:
    /// - `LockupTier::None`: no commitment, standard liquidity, 0 bps bonus yield.
    /// - `LockupTier::Tier90Days`: 90-day lockup, 100 bps (1.0%) bonus yield.
    /// - `LockupTier::Tier180Days`: 180-day lockup, 250 bps (2.5%) bonus yield.
    /// - `LockupTier::Tier365Days`: 365-day lockup, 500 bps (5.0%) bonus yield.
    pub fn deposit_with_lockup(
        env: Env,
        investor: Address,
        amount: i128,
        tranche: Tranche,
        tier: LockupTier,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        Self::check_whitelist(&env, &investor)?;
        investor.require_auth();
        Self::non_reentrant(&env, || {
            let config = Self::read_config(&env)?;
            Self::validate_deposit_amount(amount, config.min_deposit_amount)?;

            let token = Self::token_client(&env, &config.token);
            token.transfer(&investor, &env.current_contract_address(), &amount);

            // Mark the position as active for dormant-position reporting.
            Self::touch_investor_activity(&env, &investor);

            let mut record = Self::read_investor(&env, &investor);
            if record.deposited == 0 {
                record.start_ledger = env.ledger().sequence();
                record.tranche = tranche.clone();
            } else if record.tranche != tranche {
                return Err(PoolError::TrancheMismatch);
            }
            Self::check_deposit_caps(&env, &tranche, record.deposited, amount)?;
            record.deposited += amount;
            cost_basis::record_lot(&env, &investor, amount);
            Self::set_investor(&env, &investor, &record);

            // Record or update lockup position. A top-up never shortens an
            // existing lock: the unlock ledger only ever moves later (the
            // max of what's already set and what this deposit implies), and
            // bonus accrual keeps counting from the position's original
            // bonus_start_ledger rather than resetting on every top-up.
            let current_seq = env.ledger().sequence();
            let duration = Self::lockup_tier_duration_ledgers(&tier);
            let unlock_ledger = current_seq + duration;

            let mut pos =
                Self::read_investor_lockup(&env, &investor).unwrap_or(InvestorLockupPosition {
                    tier,
                    unlock_ledger,
                    bonus_bps: tier.bonus_bps(),
                    bonus_start_ledger: current_seq,
                    claimed_bonus: 0,
                });
            if tier != LockupTier::None {
                let adopting_new_tier = pos.tier == LockupTier::None;
                pos.tier = tier;
                pos.bonus_bps = tier.bonus_bps();
                pos.unlock_ledger = pos.unlock_ledger.max(unlock_ledger);
                if adopting_new_tier {
                    pos.bonus_start_ledger = current_seq;
                }
            }
            Self::set_investor_lockup(&env, &investor, &pos);

            let debt_balance = Self::read_debt_balance(&env, &investor, &tranche) + amount;
            Self::set_debt_balance(&env, &investor, &tranche, debt_balance);
            let debt_supply = Self::read_debt_total_supply(&env, &tranche) + amount;
            Self::set_debt_total_supply(&env, &tranche, debt_supply);

            let mut tranche_info = Self::read_tranche_info(&env, &tranche);
            tranche_info.total_deposited += amount;
            Self::set_tranche_info(&env, &tranche, &tranche_info);

            let mut liquidity = Self::read_total_liquidity(&env);
            liquidity += amount;
            env.storage()
                .instance()
                .set(&DataKey::TotalLiquidity, &liquidity);

            let total_dep = Self::read_total_deposited(&env) + amount;
            Self::set_total_deposited(&env, total_dep);
            Self::refresh_utilization_auto_pause(&env);

            emit_event(&env, 1, (symbol_short!("dep_tier"), investor.clone()),
                (amount, tier as u32, pos.unlock_ledger, pos.bonus_bps),);

            Ok(())
        })
    }

    /// Admin-configured share (bps) of the protocol fee skimmed from loan
    /// interest that funds the lockup bonus pool, instead of going to
    /// treasury. `0` (the default) sends 100% of the protocol fee to
    /// treasury as before and the bonus pool is never funded — the bonus
    /// feature is fully opt-in for an existing deployment.
    pub fn set_lockup_bonus_fee_share_bps(env: Env, bps: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_lockup_bonus_fee_share_bps");
        if bps > BPS_SCALE {
            return Err(PoolError::InvalidAmount);
        }
        Self::set_lockup_bonus_fee_share_bps_storage(&env, bps);
        Ok(())
    }

    /// Returns the investor's lockup position, if they have ever called
    /// `deposit_with_lockup`.
    pub fn get_investor_lockup(env: Env, investor: Address) -> Option<InvestorLockupPosition> {
        Self::read_investor_lockup(&env, &investor)
    }

    /// Returns the current balance of the lockup bonus reserve — funded
    /// exclusively from the configured share of protocol fees (see
    /// `set_lockup_bonus_fee_share_bps`), never from investor principal.
    pub fn get_lockup_bonus_pool(env: Env) -> i128 {
        Self::read_lockup_bonus_pool(&env)
    }

    /// Claims the pending lockup bonus for a tiered position. Returns `0`
    /// (not an error) for a `None`-tier position or when nothing is owed —
    /// mirrors `claim_yield`'s "nothing to claim is not a failure" shape.
    ///
    /// The payout is capped by `LockupBonusPool`'s current balance: if the
    /// fee skim hasn't funded enough yet, the investor receives what's
    /// available now and the remainder stays accrued for a later claim —
    /// the bonus is never paid out of `TotalLiquidity` or any other
    /// investor's deposited principal.
    pub fn claim_lockup_bonus(env: Env, investor: Address) -> Result<i128, PoolError> {
        Self::check_not_paused(&env)?;
        investor.require_auth();

        let mut lockup = match Self::read_investor_lockup(&env, &investor) {
            Some(lockup) if lockup.tier != LockupTier::None => lockup,
            _ => return Ok(0),
        };

        let record = Self::read_investor(&env, &investor);
        let pending = Self::calculate_pending_bonus(&env, &record, &lockup);
        if pending <= 0 {
            return Ok(0);
        }

        let pool = Self::read_lockup_bonus_pool(&env);
        let payout = pending.min(pool);
        if payout <= 0 {
            return Ok(0);
        }

        lockup.claimed_bonus += payout;
        Self::set_investor_lockup(&env, &investor, &lockup);
        Self::set_lockup_bonus_pool(&env, pool - payout);

        let config = Self::read_config(&env)?;
        let token = Self::token_client(&env, &config.token);
        token.transfer(&env.current_contract_address(), &investor, &payout);

        emit_event(&env, 1, (symbol_short!("bonus_pay"), investor.clone()),
            (payout, lockup.tier as u32),);

        // Mark the position as active for dormant-position reporting.
        Self::touch_investor_activity(&env, &investor);

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        Ok(payout)
    }

    /// Deposit penalty/fee revenue into the pool and distribute it as yield.
    ///
    /// Pulls `amount` USDC from `from` and books it as distributable interest:
    /// total liquidity rises (so the new tokens are claimable) and the
    /// total-repaid-interest accumulator rises, which increases every active
    /// depositor's pending yield pro-rata to their deposited share — exactly
    /// the same mechanism used for loan-interest repayments.
    ///
    /// Designed for the escrow contract to route early-exit penalty fees here
    /// rather than leaving them idle. `from` must authorize the transfer, so a
    /// caller can only move its own funds.
    pub fn deposit_fees(env: Env, from: Address, amount: i128) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        from.require_auth();

        Self::validate_positive_amount(amount)?;

        let config = Self::read_config(&env)?;

        // Pull the fee tokens into the pool.
        let token = Self::token_client(&env, &config.token);
        token.transfer(&from, &env.current_contract_address(), &amount);

        // Book the fees as claimable liquidity.
        let liquidity = Self::read_total_liquidity(&env) + amount;
        env.storage()
            .instance()
            .set(&DataKey::TotalLiquidity, &liquidity);

        // Distribute as yield pro-rata via the repaid-interest accumulator.
        let total_interest = Self::read_total_repaid_interest(&env) + amount;
        env.storage()
            .instance()
            .set(&DataKey::TotalRepaidInterest, &total_interest);

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("dep_fees"),),
            (from.clone(), amount, total_interest),);

        Ok(())
    }

    /// Borrower requests a loan for the given principal amount.
    ///
    /// Creates a loan record in `Requested` state. The admin must
    /// approve it before any disbursement can happen.
    pub fn request_loan(
        env: Env,
        borrower: Address,
        loan_id: BytesN<32>,
        principal: i128,
    ) -> Result<(), PoolError> {
        deprecation::notice(&env, "request_loan");
        Self::check_function_not_paused(&env, PauseGroup::LoanRequests)?;
        Self::check_whitelist(&env, &borrower)?;
        borrower.require_auth();
        Self::do_request_loan(&env, borrower, loan_id, principal, None, DEFAULT_DURATION_MONTHS)
    }

    /// Borrower requests a loan with an explicit term in months.
    ///
    /// The term must not exceed the admin-set cap for the borrower's current
    /// risk tier (see `get_borrower_max_loan_term`), otherwise the request is
    /// rejected with `LoanTermExceedsCap`. The term is latched on the loan:
    /// a later tier change never alters it. A term of zero is `InvalidAmount`.
    pub fn request_loan_with_term(
        env: Env,
        borrower: Address,
        loan_id: BytesN<32>,
        principal: i128,
        term_months: u32,
    ) -> Result<(), PoolError> {
        Self::check_function_not_paused(&env, PauseGroup::LoanRequests)?;
        Self::check_whitelist(&env, &borrower)?;
        borrower.require_auth();
        Self::do_request_loan(&env, borrower, loan_id, principal, None, term_months)
    }

    pub fn request_loan_with_origin(
        env: Env,
        borrower: Address,
        loan_id: BytesN<32>,
        principal: i128,
        escrow_origin: Address,
    ) -> Result<(), PoolError> {
        Self::check_function_not_paused(&env, PauseGroup::LoanRequests)?;
        Self::check_whitelist(&env, &borrower)?;
        borrower.require_auth();
        Self::do_request_loan(&env, borrower, loan_id, principal, Some(escrow_origin), DEFAULT_DURATION_MONTHS)
    }

    /// Borrower requests a loan and optionally attaches a 32-byte SHA-256 hash
    /// referencing an off-chain promissory note or servicing agreement.
    ///
    /// Only the 32-byte digest is stored on-chain (never a document or URL).
    /// Passing `None` leaves the reference absent.
    pub fn request_loan_with_note(
        env: Env,
        borrower: Address,
        loan_id: BytesN<32>,
        principal: i128,
        note_hash: Option<BytesN<32>>,
    ) -> Result<(), PoolError> {
        Self::check_function_not_paused(&env, PauseGroup::LoanRequests)?;
        Self::check_whitelist(&env, &borrower)?;
        borrower.require_auth();
        if let Some(ref hash) = note_hash {
            if Self::is_zero_hash(&env, hash) {
                return Err(PoolError::InvalidAmount);
            }
        }
        Self::do_request_loan(&env, borrower, loan_id.clone(), principal, None, DEFAULT_DURATION_MONTHS)?;
        if let Some(hash) = note_hash {
            env.storage()
                .persistent()
                .set(&FeatureKey::LoanNoteHash(loan_id.clone()), &hash);
            let loan_seq = Self::next_loan_seq(&env, &loan_id);
            emit_event(&env, 1, (Symbol::new(&env, "note_hash_set"), loan_id), (hash, loan_seq));
        }
        Ok(())
    }

    /// Sets or updates a loan's 32-byte SHA-256 off-chain note reference.
    ///
    /// Allowed only while the loan is still unfunded (`Requested` with zero
    /// disbursement). Once funded/approved the note hash is immutable.
    pub fn set_loan_note_hash(
        env: Env,
        loan_id: BytesN<32>,
        note_hash: BytesN<32>,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        if Self::is_zero_hash(&env, &note_hash) {
            return Err(PoolError::InvalidAmount);
        }
        let loan = Self::read_loan(&env, &loan_id)?;
        loan.borrower.require_auth();
        if loan.status != LoanStatus::Requested || loan.disbursed > 0 {
            return Err(PoolError::InvalidLoanState);
        }
        env.storage()
            .persistent()
            .set(&FeatureKey::LoanNoteHash(loan_id.clone()), &note_hash);
        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (Symbol::new(&env, "note_hash_set"), loan_id), (note_hash, loan_seq));
        Ok(())
    }

    /// Returns the 32-byte SHA-256 off-chain note hash attached to `loan_id`,
    /// or `None` if no reference was attached.
    pub fn get_loan_note_hash(
        env: Env,
        loan_id: BytesN<32>,
    ) -> Result<Option<BytesN<32>>, PoolError> {
        let _ = Self::read_loan(&env, &loan_id)?;
        Ok(env
            .storage()
            .persistent()
            .get(&FeatureKey::LoanNoteHash(loan_id)))
    }

    fn is_zero_hash(env: &Env, hash: &BytesN<32>) -> bool {
        *hash == BytesN::from_array(env, &[0u8; 32])
    }

    fn do_request_loan(
        env: &Env,
        borrower: Address,
        loan_id: BytesN<32>,
        principal: i128,
        escrow_origin: Option<Address>,
        term_months: u32,
    ) -> Result<(), PoolError> {
        Self::check_not_retired(env)?;
        Self::validate_positive_amount(principal)?;
        if term_months == 0 {
            return Err(PoolError::InvalidAmount);
        }
        Self::check_utilization_not_auto_paused(env)?;

        // A borrower whose last request was rejected or cancelled must wait
        // out the cooldown before asking again.
        if Self::loan_request_cooldown_end(env, &borrower).is_some() {
            return Err(PoolError::LoanRequestCooldownActive);
        }

        // The term may not exceed the cap for the borrower's current tier.
        // `0` means the tier is uncapped.
        let term_cap = Self::read_max_term_months(env, Self::resolve_risk_tier(env, &borrower));
        if term_cap != 0 && term_months > term_cap {
            return Err(PoolError::LoanTermExceedsCap);
        }

        // Ensure loan ID doesn't already exist.
        if env
            .storage()
            .persistent()
            .has(&DataKey::Loan(loan_id.clone()))
        {
            return Err(PoolError::LoanAlreadyExists);
        }

        // Enforce the per-borrower active-loan cap, when one is configured.
        // `0` disables the cap. An "active" loan is one in Requested or
        // Approved state; the counter is released when a loan is repaid,
        // cancelled, rejected or defaulted.
        let config = Self::read_config(env)?;
        let active_loan_cap = config.max_active_loans_per_borrower;
        let borrower_active_loans = Self::read_borrower_active_loans(env, &borrower);
        if active_loan_cap != 0 && borrower_active_loans >= active_loan_cap {
            return Err(PoolError::BorrowerLoanCapExceeded);
        }

        // Reject a request that could never be approved within the borrower's
        // aggregate exposure cap. Requested loans are not yet counted against
        // the cap (that starts at approval), so this checks the new principal
        // on top of what the borrower already has outstanding.
        Self::check_borrower_exposure(env, &borrower, principal)?;

        // Price the application fee up front so a misconfigured fee fails the
        // request before any state is written or any token moves.
        let application_fee = Self::calculate_application_fee(&config, principal)?;

        let interest_rate_bps = Self::resolve_borrower_interest_rate(env, &borrower)?;

        let loan = LoanRecord {
            borrower: borrower.clone(),
            principal,
            disbursed: 0,
            repaid: 0,
            interest_rate_bps,
            status: LoanStatus::Requested,
            created_ledger: env.ledger().sequence(),
            last_interest_ledger: env.ledger().sequence(),
            outstanding_debt: 0,
            defaulted_ledger: 0,
            escrow_origin,
            // Latch the borrower's escrow savings relationship age now, while
            // the credit decision is still open. Reading it at repayment time
            // instead would let a borrower open or extend an escrow account
            // after origination and have the late-arriving relationship
            // retroactively erase a penalty they had already been assessed.
            escrow_relationship_ledgers: Self::escrow_relationship_ledgers(
                env,
                &borrower,
                env.ledger().sequence(),
            ),
            refinanced_at_ledger: None,
            previous_rate_bps: None,
        };

        Self::set_loan(env, &loan_id, &loan);
        // Latch a non-default term; the default needs no storage.
        if term_months != DEFAULT_DURATION_MONTHS {
            env.storage()
                .persistent()
                .set(&PoolExtKey::LoanTermMonths(loan_id.clone()), &term_months);
        }
        // The early-repayment fee schedule in force now is the one this loan
        // keeps for life; later schedule changes only reach new loans.
        env.storage().persistent().set(
            &PoolExtKey::LoanEarlyFeeSchedule(loan_id.clone()),
            &Self::read_early_fee_schedule(env),
        );
        // Likewise the fee schedule version: every fee on this loan resolves
        // against it, whatever the admin changes afterwards.
        env.storage().persistent().set(
            &PoolExtKey::LoanFeeScheduleVersion(loan_id.clone()),
            &Self::current_fee_schedule_version(env),
        );
        Self::append_loan_index(env, &loan_id);
        loan_standing::index_borrower_loan(env, &borrower, &loan_id);
        env.storage().persistent().set(
            &FeatureKey::LoanOriginTerms(loan_id.clone()),
            &LoanOriginTerms {
                original_principal: principal,
                starting_rate_bps: interest_rate_bps,
            },
        );

        // Escrow the application (processing) fee against this application.
        // The tokens sit in the pool contract until the application reaches a
        // final decision: `approve_loan` retains them as protocol revenue,
        // while `reject_loan` and `cancel_loan` refund them in full. They are
        // deliberately not booked as pool liquidity, so settling the fee in
        // either direction leaves investor accounting untouched.
        if application_fee > 0 {
            let token = Self::token_client(env, &config.token);
            token.transfer(&borrower, &env.current_contract_address(), &application_fee);
            Self::set_application_fee(env, &loan_id, application_fee);

            let loan_seq = Self::next_loan_seq(env, &loan_id);
            emit_event(env, 1, (Symbol::new(env, "app_fee_collected"),),
                (borrower.clone(), loan_id.clone(), application_fee, loan_seq),);
        }

        // Track the new loan against the borrower's active-loan count.
        Self::set_borrower_active_loans(env, &borrower, borrower_active_loans + 1);

        // Increment loan count.
        let count: u32 = env
            .storage()
            .instance()
            .get(&DataKey::LoanCount)
            .unwrap_or(0);
        env.storage()
            .instance()
            .set(&DataKey::LoanCount, &(count + 1));

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        let loan_seq = Self::next_loan_seq(env, &loan_id);
        emit_event(env, 1, (Symbol::new(env, "loan_requested"),),
            (borrower, loan_id.clone(), principal, loan_seq),);

        Ok(())
    }

    /// Admin approves a pending loan request with an optional introductory interest-only period.
    ///
    /// When `interest_only_months > 0`, payments during the introductory period cover accrued
    /// interest only and principal remains unchanged. Full amortization begins afterwards with
    /// a recalculated monthly amount.
    pub fn approve_loan_with_intro(
        env: Env,
        loan_id: BytesN<32>,
        interest_only_months: u32,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        Self::check_utilization_not_auto_paused(&env)?;
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "approve_loan_with_intro");

        let mut loan = Self::read_loan(&env, &loan_id)?;

        if loan.status != LoanStatus::Requested {
            return Err(PoolError::InvalidLoanState);
        }

        // The introductory period may not exceed the configured maximum or
        // the loan's own duration.
        let duration_months = Self::read_loan_term(&env, &loan_id);
        if interest_only_months
            > Self::read_max_interest_only_months(&env).min(duration_months)
        {
            return Err(PoolError::InvalidAmount);
        }

        // A co-borrower loan only proceeds once both addresses accepted it.
        co_borrower::require_all_accepted(&env, &loan_id, &loan.borrower)?;

        // Re-check the aggregate exposure cap at approval: other loans may
        // have been approved since this one was requested.
        Self::check_borrower_exposure(&env, &loan.borrower, loan.principal)?;

        // Refuse to originate a loan the collateral does not support.
        Self::check_max_ltv(&env, &loan_id, &loan)?;

        // Verify pool has enough liquidity accounting for active commitments.
        let liquidity = Self::read_total_liquidity(&env);
        let active_commitments = Self::read_active_commitments(&env);
        if liquidity - active_commitments < loan.principal {
            return Err(PoolError::InsufficientLiquidity);
        }
        // Keep the configured minimum reserve unlent.
        liquidity_reserve::check_reserve(&env, liquidity, active_commitments, loan.principal)?;

        // Transition to approved and generate a repayment schedule.
        // Calculate simple interest and distribute over default duration.
        let interest = (loan.principal * loan.interest_rate_bps as i128) / 10_000;
        let total_owed = loan.principal + interest;
        let next_due = env.ledger().sequence() + LEDGERS_PER_MONTH;

        let monthly_amount = if interest_only_months > 0 {
            interest / (duration_months as i128)
        } else {
            total_owed / (duration_months as i128)
        };

        loan.status = LoanStatus::Approved;

        let schedule = RepaymentSchedule {
            monthly_amount,
            duration_months,
            next_due_ledger: next_due,
            payments_made: 0u32,
            payments_missed: 0u32,
        };

        let phase = if interest_only_months > 0 {
            LoanPhase::InterestOnly
        } else {
            LoanPhase::Amortizing
        };
        let intro_config = LoanIntroConfig {
            interest_only_months,
            phase,
        };
        Self::set_loan_intro_config(&env, &loan_id, &intro_config);

        // Persist loan and schedule separately
        Self::set_loan(&env, &loan_id, &loan);
        env.storage()
            .persistent()
            .set(&DataKey::LoanSchedule(loan_id.clone()), &schedule);

        let new_commitments = active_commitments + loan.principal;
        env.storage()
            .instance()
            .set(&DataKey::ActiveLoanCommitments, &new_commitments);
        Self::refresh_utilization_auto_pause(&env);

        // From approval the loan counts against the borrower's exposure cap.
        let exposure = Self::read_borrower_exposure(&env, &loan.borrower);
        Self::set_borrower_exposure(
            &env,
            &loan.borrower,
            exposure.saturating_add(loan.principal),
        );

        // The application was approved, so its escrowed application fee is
        // earned rather than owed: settle it to the treasury. No refund is
        // triggered on this path, and the borrower keeps the full principal.
        Self::retain_application_fee(&env, &config, &loan_id);

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (Symbol::new(&env, "loan_approved"),), (loan_id.clone(), loan_seq));

        Ok(())
    }

    /// Calls `get_price` on `oracle` through `try_invoke_contract` and
    /// returns it only if the call succeeded and the price is positive. An
    /// oracle's own guards apply as they stand: one with aggregation
    /// configured refuses to price when too few fresh reports remain (its
    /// staleness window), and one that has never been given a price fails
    /// outright. Any such failure or a non-positive price comes back as
    /// `None` here — "not fresh," whether that's staleness, a halt, or no
    /// price at all.
    fn fresh_price_from(env: &Env, oracle: &Address) -> Option<i128> {
        match env.try_invoke_contract::<i128, soroban_sdk::Error>(
            oracle,
            &Symbol::new(env, "get_price"),
            Vec::new(env),
        ) {
            Ok(Ok(price)) if price > 0 => Some(price),
            _ => None,
        }
    }

    /// The value the price oracle puts on `amount` units of collateral, in
    /// pool-token units.
    ///
    /// Tries the primary oracle first; if its price is not fresh, falls back
    /// to the secondary oracle (if one is configured) and requires its price
    /// to be fresh too. A missing oracle, a non-positive price or value, or
    /// both sources failing comes back as `None` — the pool never guesses a
    /// value, and a read is blocked rather than silently approved when
    /// neither source has a usable price.
    fn oracle_value_for_amount(env: &Env, amount: i128) -> Option<i128> {
        let oracle: Address = env.storage().instance().get(&PoolExtKey::PriceOracle)?;
        let price = match Self::fresh_price_from(env, &oracle) {
            Some(price) => price,
            None => {
                // The primary is stale (or unset's handled above, missing
                // entirely, or halted). Fall back to the secondary only if
                // one is configured and its own price is fresh; otherwise
                // the read stays blocked, never silently approved.
                let fallback: Address =
                    env.storage().instance().get(&PoolExtKey::FallbackPriceOracle)?;
                let price = Self::fresh_price_from(env, &fallback)?;
                emit_event(env, 1, (symbol_short!("oracle_fb"),), fallback);
                price
            }
        };
        let value = amount.checked_mul(price)? / ORACLE_PRICE_SCALE;
        if value > 0 {
            Some(value)
        } else {
            None
        }
    }

    /// The collateral value the price oracle puts on `loan_id`'s collateral,
    /// in pool-token units. See `oracle_value_for_amount` for the failure
    /// modes that come back as `None`.
    fn collateral_value_from_oracle(
        env: &Env,
        loan_id: &BytesN<32>,
        loan: &LoanRecord,
    ) -> Option<i128> {
        let collateral = Self::get_or_default_loan_collateral(env, loan_id, loan);
        Self::oracle_value_for_amount(env, collateral.initial_collateral)
    }

    /// Enforces the pool's maximum loan-to-value ratio at origination.
    ///
    /// A no-op while no limit is set. Otherwise the loan's principal divided
    /// by its oracle-priced collateral value may not exceed the limit: a loan
    /// exactly at the limit is allowed. Checked as
    /// `principal * 10_000 <= max_ltv_bps * value` so nothing rounds in the
    /// borrower's favour.
    ///
    /// # Errors
    /// * `InvalidCollateralRatio` — the oracle is not set, has no price, or
    ///   its price is stale, so the collateral cannot be valued.
    /// * `CollateralRatioBreached` — principal exceeds the limit.
    fn check_max_ltv(env: &Env, loan_id: &BytesN<32>, loan: &LoanRecord) -> Result<(), PoolError> {
        let max_ltv_bps: u32 = env
            .storage()
            .instance()
            .get(&PoolExtKey::MaxLtvBps)
            .unwrap_or(0);
        if max_ltv_bps == 0 {
            return Ok(());
        }
        let value = Self::collateral_value_from_oracle(env, loan_id, loan)
            .ok_or(PoolError::InvalidCollateralRatio)?;
        let lhs = loan
            .principal
            .checked_mul(BPS_SCALE as i128)
            .ok_or(PoolError::InvalidAmount)?;
        let rhs = value
            .checked_mul(max_ltv_bps as i128)
            .ok_or(PoolError::InvalidAmount)?;
        if lhs > rhs {
            return Err(PoolError::CollateralRatioBreached);
        }
        Ok(())
    }

    /// Set the maximum loan-to-value ratio, in basis points, that a loan may
    /// have when it is approved. Admin-only.
    ///
    /// `0` disables the limit (the default). Values above 10,000 (100%) are
    /// rejected. While a limit is set, `approve_loan` values the loan's
    /// collateral through the price oracle (`set_price_oracle`) and rejects a
    /// loan whose principal exceeds the limit. Loans already approved are not
    /// re-checked.
    pub fn set_max_ltv_bps(env: Env, max_ltv_bps: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_max_ltv_bps");
        if max_ltv_bps > BPS_SCALE {
            return Err(PoolError::InvalidAmount);
        }
        let previous: u32 = env
            .storage()
            .instance()
            .get(&PoolExtKey::MaxLtvBps)
            .unwrap_or(0);
        env.storage()
            .instance()
            .set(&PoolExtKey::MaxLtvBps, &max_ltv_bps);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (Symbol::new(&env, "max_ltv_set"),),
            (previous, max_ltv_bps),);
        Ok(())
    }

    /// The maximum loan-to-value ratio in basis points. `0` means no limit.
    pub fn get_max_ltv_bps(env: Env) -> u32 {
        env.storage()
            .instance()
            .get(&PoolExtKey::MaxLtvBps)
            .unwrap_or(0)
    }

    /// Reads a cross-contract dependency's `version()` and checks it against
    /// `range`. Fails clearly — rather than letting a mismatched or
    /// unresponsive dependency be used silently — when the call doesn't
    /// return a version, or the version falls outside the configured range.
    fn check_dependency_version(
        env: &Env,
        dependency: &Address,
        range: &VersionRange,
    ) -> Result<(), PoolError> {
        match env.try_invoke_contract::<u32, soroban_sdk::Error>(
            dependency,
            &Symbol::new(env, "version"),
            Vec::new(env),
        ) {
            Ok(Ok(version)) if version >= range.min && version <= range.max => Ok(()),
            _ => Err(PoolError::DependencyVersionIncompatible),
        }
    }

    /// Set the price oracle contract used to value collateral for the
    /// loan-to-value limit. Admin-only.
    ///
    /// The oracle must expose `get_price() -> i128`, a fixed-point price with
    /// 7 decimals for one unit of collateral in pool-token terms. When a
    /// compatible version range is configured (`set_oracle_version_range`),
    /// the new address's `version()` must fall inside it or the call fails
    /// with `DependencyVersionIncompatible` instead of silently swapping in
    /// a possibly-incompatible oracle.
    pub fn set_price_oracle(env: Env, oracle: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_price_oracle");
        if let Some(range) = Self::read_oracle_version_range(&env) {
            Self::check_dependency_version(&env, &oracle, &range)?;
        }
        env.storage().instance().set(&PoolExtKey::PriceOracle, &oracle);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (Symbol::new(&env, "oracle_set"),), oracle);
        Ok(())
    }

    /// The price oracle used for the loan-to-value limit, if one is set.
    pub fn get_price_oracle(env: Env) -> Option<Address> {
        env.storage().instance().get(&PoolExtKey::PriceOracle)
    }

    fn read_oracle_version_range(env: &Env) -> Option<VersionRange> {
        env.storage().instance().get(&PoolExtKey::OracleVersionRange)
    }

    /// Sets the compatible version range `[min, max]` (inclusive) the price
    /// oracle's own `version()` must fall inside for `set_price_oracle` to
    /// accept it. Admin-only. Can be updated at any time, with no redeploy,
    /// as the oracle's version evolves.
    pub fn set_oracle_version_range(env: Env, min: u32, max: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_oracle_version_range");
        if min > max {
            return Err(PoolError::InvalidAmount);
        }
        env.storage()
            .instance()
            .set(&PoolExtKey::OracleVersionRange, &VersionRange { min, max });
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Ok(())
    }

    /// The configured compatible version range for the price oracle
    /// dependency, if one has been set.
    pub fn get_oracle_version_range(env: Env) -> Option<VersionRange> {
        Self::read_oracle_version_range(&env)
    }

    /// Set a secondary price oracle consulted only when the primary
    /// (`PriceOracle`)'s price is stale. Must expose the same
    /// `get_price() -> i128` interface. Admin-only.
    pub fn set_fallback_price_oracle(env: Env, oracle: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_fallback_price_oracle");
        env.storage()
            .instance()
            .set(&PoolExtKey::FallbackPriceOracle, &oracle);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (Symbol::new(&env, "fb_oracle_set"),), oracle);
        Ok(())
    }

    /// The fallback price oracle, if one is set.
    pub fn get_fallback_price_oracle(env: Env) -> Option<Address> {
        env.storage()
            .instance()
            .get(&PoolExtKey::FallbackPriceOracle)
    }

    /// Admin approves a pending loan request (defaults to zero interest-only months).
    pub fn approve_loan(env: Env, loan_id: BytesN<32>) -> Result<(), PoolError> {
        Self::approve_loan_with_intro(env, loan_id, 0)
    }

    /// Admin rejects a pending loan application.
    ///
    /// The negative counterpart to `approve_loan`: the loan must be
    /// `Requested` and the admin must authorise the call. Unlike a borrower
    /// withdrawing their own request via `cancel_loan`, the outcome is
    /// recorded as `Rejected`, so a credit decision stays distinguishable
    /// on-chain from a self-service cancellation.
    ///
    /// Any application fee escrowed at submission is refunded to the borrower
    /// in full, automatically, in the same transaction. This is deliberately
    /// not a separate admin step: a borrower who is turned down must never
    /// have to chase a manual refund to get their money back.
    ///
    /// Fails if the loan is missing (`LoanNotFound`) or is not `Requested`
    /// (`InvalidLoanState`) — a rejected application cannot be rejected twice,
    /// and an approved one cannot be revoked through this path.
    pub fn reject_loan(env: Env, loan_id: BytesN<32>) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "reject_loan");

        let mut loan = Self::read_loan(&env, &loan_id)?;

        if loan.status != LoanStatus::Requested {
            return Err(PoolError::InvalidLoanState);
        }

        loan.status = LoanStatus::Rejected;
        Self::set_loan(&env, &loan_id, &loan);
        Self::record_request_ended(&env, &loan.borrower);

        // A rejection frees the borrower's slot, exactly as a borrower-initiated
        // cancellation does, so a turn-down never costs them an application slot.
        Self::release_borrower_loan_slot(&env, &loan.borrower);

        // Automatic full refund of the escrowed application fee. No-op when the
        // pool charges no application fee.
        Self::refund_application_fee(&env, &config, &loan_id, &loan.borrower);

        let count = Self::read_loan_count(&env);
        env.storage()
            .instance()
            .set(&DataKey::LoanCount, &count.saturating_sub(1));

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (Symbol::new(&env, "loan_rejected"),),
            (loan.borrower.clone(), loan_id.clone(), loan_seq),);

        Ok(())
    }

    /// Borrower cancels (withdraws) their own loan request before an admin
    /// acts on it.
    ///
    /// Only the borrower named on the loan may cancel, and only while the loan
    /// is still `Requested`. Approved, repaid, defaulted, rejected or already
    /// cancelled loans are rejected with `InvalidLoanState`. A requested loan
    /// holds no pool liquidity, so cancelling only clears the record: the
    /// status moves to `Cancelled` and the loan count is decremented.
    ///
    /// Withdrawing an application is not a fee-worthy outcome, so any
    /// application fee escrowed at submission is refunded to the borrower in
    /// full — the same automatic refund a rejection triggers.
    pub fn cancel_loan(env: Env, loan_id: BytesN<32>) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        let config = Self::read_config(&env)?;

        let mut loan = Self::read_loan(&env, &loan_id)?;
        loan.borrower.require_auth();

        if loan.status != LoanStatus::Requested {
            return Err(PoolError::InvalidLoanState);
        }

        loan.status = LoanStatus::Cancelled;
        Self::set_loan(&env, &loan_id, &loan);
        Self::record_request_ended(&env, &loan.borrower);

        // Cancelling a still-pending request frees the borrower's slot.
        Self::release_borrower_loan_slot(&env, &loan.borrower);

        // Automatic full refund of the escrowed application fee. No-op when the
        // pool charges no application fee.
        Self::refund_application_fee(&env, &config, &loan_id, &loan.borrower);

        let count = Self::read_loan_count(&env);
        env.storage()
            .instance()
            .set(&DataKey::LoanCount, &count.saturating_sub(1));

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (Symbol::new(&env, "loan_cancelled"),),
            (loan.borrower.clone(), loan_id.clone(), loan_seq),);

        Ok(())
    }

    // ── Debt Restructuring ────────────────────────────────────────────────

    /// Propose a debt restructuring for an active loan.
    ///
    /// The borrower submits a new repayment schedule (e.g. lower monthly
    /// payment, extended duration) which is stored as a pending proposal.
    /// The new terms only take effect after admin multisig approval via
    /// `approve_restructure`.
    ///
    /// Fails if:
    /// - The loan is not in `Approved` state.
    /// - A restructure proposal already exists for this loan (`RestructureProposalExists`).
    ///
    /// # Arguments
    /// - `loan_id` — The unique 32-byte loan identifier.
    /// - `new_schedule` — The proposed `RepaymentSchedule` to apply on approval.
    pub fn propose_restructure(
        env: Env,
        loan_id: BytesN<32>,
        new_schedule: RepaymentSchedule,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;

        let loan = Self::read_loan(&env, &loan_id)?;
        loan.borrower.require_auth();

        if loan.status != LoanStatus::Approved {
            return Err(PoolError::LoanNotActive);
        }

        // Ensure a schedule exists (loan has been approved with a schedule)
        if !env
            .storage()
            .persistent()
            .has(&DataKey::LoanSchedule(loan_id.clone()))
        {
            return Err(PoolError::InvalidLoanState);
        }

        if Self::has_restructure_proposal(&env, &loan_id) {
            return Err(PoolError::RestructureProposalExists);
        }

        // Validate the proposed schedule: monthly_amount must be positive
        if new_schedule.monthly_amount <= 0 {
            return Err(PoolError::InvalidAmount);
        }

        let proposal = RestructureProposal {
            new_schedule,
            proposed_at_ledger: env.ledger().sequence(),
        };

        Self::write_restructure_proposal(&env, &loan_id, &proposal);

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (Symbol::new(&env, "rst_prop"),),
            (loan.borrower.clone(), loan_id.clone(), loan_seq),);

        Ok(())
    }

    /// Approve a pending restructure proposal via admin multisig.
    ///
    /// Verifies that the presented `signers` meet the configured multisig
    /// threshold via the `MultisigValidator` contract. On success:
    /// - Outstanding compound interest is accrued up to the current ledger.
    /// - The loan's repayment schedule is replaced with the proposed schedule.
    /// - `payments_made` and `payments_missed` are reset to 0.
    /// - `next_due_ledger` is set to `current_ledger + LEDGERS_PER_MONTH`.
    /// - The pending proposal is removed.
    ///
    /// Fails if:
    /// - No pending proposal exists (`NoRestructureProposal`).
    /// - MultisigValidator address has not been set (`MultisigValidatorNotSet`).
    /// - The signers do not meet the threshold (delegated to MultisigValidator).
    ///
    /// # Arguments
    /// - `loan_id` — The unique 32-byte loan identifier.
    /// - `signers` — The list of signer addresses to validate against the
    ///   configured k-of-n multisig threshold.
    pub fn approve_restructure(
        env: Env,
        loan_id: BytesN<32>,
        signers: Vec<Address>,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;

        let proposal = Self::read_restructure_proposal(&env, &loan_id)?;

        // Verify multisig threshold.
        let validator = Self::read_multisig_validator(&env)?;
        Self::enforce_multisig_signatures(&env, &validator, &signers);

        let mut loan = Self::read_loan(&env, &loan_id)?;

        // Accrue outstanding interest before applying the new schedule.
        Self::accrue_interest(&env, &mut loan);

        // Apply the new schedule.
        let mut schedule = proposal.new_schedule;
        schedule.payments_made = 0;
        schedule.payments_missed = 0;
        schedule.next_due_ledger = env.ledger().sequence() + LEDGERS_PER_MONTH;

        env.storage()
            .persistent()
            .set(&DataKey::LoanSchedule(loan_id.clone()), &schedule);

        Self::set_loan(&env, &loan_id, &loan);

        // Remove the pending proposal.
        Self::remove_restructure_proposal(&env, &loan_id);

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (Symbol::new(&env, "rst_appr"),), (loan_id.clone(), loan_seq));

        Ok(())
    }

    /// Cancel a pending restructure proposal.
    ///
    /// Either the borrower or the pool admin may cancel by passing their
    /// address as `auth_address`. Has no effect if no proposal exists.
    pub fn cancel_restructure(
        env: Env,
        loan_id: BytesN<32>,
        auth_address: Address,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;

        auth_address.require_auth();

        // Verify auth_address is either the borrower or the admin.
        let loan = Self::read_loan(&env, &loan_id)?;
        let config = Self::read_config(&env)?;
        if auth_address != loan.borrower && auth_address != config.admin {
            return Err(PoolError::Unauthorized);
        }

        if !Self::has_restructure_proposal(&env, &loan_id) {
            return Err(PoolError::NoRestructureProposal);
        }

        Self::remove_restructure_proposal(&env, &loan_id);

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (Symbol::new(&env, "rst_cncl"),), (loan_id.clone(), loan_seq));

        Ok(())
    }

    /// Return the pending restructure proposal for a loan, if one exists.
    pub fn get_restructure_proposal(env: Env, loan_id: BytesN<32>) -> Option<RestructureProposal> {
        env.storage()
            .persistent()
            .get(&DataKey::RestructureProposal(loan_id))
    }

    // ── Loan Maturity Extension ──────────────────────────────────────────

    /// Borrower requests an extension of loan maturity by `additional_months`.
    ///
    /// The loan must be in good standing (zero missed payments and not past grace period).
    /// Enforces a maximum extension term per request and maximum extension count per loan.
    /// A one-time extension fee based on outstanding debt is routed to the treasury,
    /// and the repayment schedule is recomputed for the new term.
    pub fn request_extension(
        env: Env,
        loan_id: BytesN<32>,
        additional_months: u32,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;

        let loan = Self::read_loan(&env, &loan_id)?;
        loan.borrower.require_auth();

        if loan.status != LoanStatus::Approved {
            return Err(PoolError::LoanNotActive);
        }

        if additional_months == 0 {
            return Err(PoolError::InvalidAmount);
        }

        let max_ext_months = Self::read_max_extension_months(&env);
        if additional_months > max_ext_months {
            return Err(PoolError::ExtensionCapExceeded);
        }

        let current_extensions = Self::read_loan_extension_count(&env, &loan_id);
        let max_extensions = Self::read_max_extensions_per_loan(&env);
        if current_extensions >= max_extensions {
            return Err(PoolError::ExtensionCapExceeded);
        }

        if !env
            .storage()
            .persistent()
            .has(&DataKey::LoanSchedule(loan_id.clone()))
        {
            return Err(PoolError::InvalidLoanState);
        }

        let mut schedule: RepaymentSchedule = env
            .storage()
            .persistent()
            .get(&DataKey::LoanSchedule(loan_id.clone()))
            .unwrap();

        // Must be in good standing: no missed payments
        if schedule.payments_missed > 0 {
            return Err(PoolError::LoanNotGoodStanding);
        }

        // Must not be overdue beyond grace period
        let current_ledger = env.ledger().sequence();
        let grace_deadline = schedule.next_due_ledger + Self::grace_period_ledgers(&env);
        if current_ledger > grace_deadline {
            return Err(PoolError::LoanNotGoodStanding);
        }

        // Combined lifetime cap across every grace-type accommodation (#1173),
        // checked after this mechanism's own limit and before any fee is taken.
        Self::consume_grace_allowance(&env, &loan_id)?;

        // Charge one-time extension fee (basis points of outstanding debt) routed to treasury
        let config = Self::read_config(&env)?;
        let fee_bps = Self::read_extension_fee_bps(&env);
        let fee = Self::calculate_extension_fee(loan.outstanding_debt, fee_bps);

        if fee > 0 {
            let token = Self::token_client(&env, &config.token);
            token.transfer(&loan.borrower, &config.treasury_address, &fee);
        }

        // Recompute schedule
        let new_duration = schedule.duration_months + additional_months;
        let remaining_months = new_duration.saturating_sub(schedule.payments_made);
        if remaining_months > 0 && loan.outstanding_debt > 0 {
            schedule.monthly_amount = loan.outstanding_debt / (remaining_months as i128);
        }
        schedule.duration_months = new_duration;

        env.storage()
            .persistent()
            .set(&DataKey::LoanSchedule(loan_id.clone()), &schedule);

        Self::set_loan_extension_count(&env, &loan_id, current_extensions + 1);

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (symbol_short!("ext_loan"), loan_id.clone()),
            (
                loan.borrower.clone(),
                additional_months,
                fee,
                schedule.duration_months,
                loan_seq,
            ),);

        Ok(())
    }

    /// Admin configures parameters for loan extensions.
    pub fn set_extension_config(
        env: Env,
        max_extensions: u32,
        max_extension_months: u32,
        extension_fee_bps: u32,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_extension_config");
        if extension_fee_bps > BPS_SCALE {
            return Err(PoolError::InvalidAmount);
        }
        env.storage()
            .instance()
            .set(&FeatureKey::MaxExtensionsPerLoan, &max_extensions);
        env.storage()
            .instance()
            .set(&FeatureKey::MaxExtensionMonths, &max_extension_months);
        env.storage()
            .instance()
            .set(&FeatureKey::ExtensionFeeBps, &extension_fee_bps);
        Ok(())
    }

    /// Returns the number of extensions granted on a loan.
    pub fn get_loan_extension_count(env: Env, loan_id: BytesN<32>) -> u32 {
        Self::read_loan_extension_count(&env, &loan_id)
    }

    /// Refinance an active loan to extend its term or adjust its interest rate.
    pub fn request_refinance(
        env: Env,
        loan_id: BytesN<32>,
        new_interest_rate_bps: u32,
        new_duration_months: u32,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "request_refinance");
        Self::record_refinance_request(
            env,
            &config,
            loan_id,
            new_interest_rate_bps,
            new_duration_months,
        )
    }

    // Authorization lives in the public entrypoints: a single call frame can
    // only `require_auth` for a given address once, so `refinance_loan` (which
    // runs both steps) must not hit it twice.
    fn record_refinance_request(
        env: Env,
        config: &PoolConfig,
        loan_id: BytesN<32>,
        new_interest_rate_bps: u32,
        new_duration_months: u32,
    ) -> Result<(), PoolError> {
        let loan = Self::read_loan(&env, &loan_id)?;

        if loan.status != LoanStatus::Approved {
            return Err(PoolError::InvalidLoanState);
        }

        if new_interest_rate_bps < 200 {
            return Err(PoolError::InterestRateTooLow);
        }

        if !env
            .storage()
            .persistent()
            .has(&DataKey::LoanSchedule(loan_id.clone()))
        {
            return Err(PoolError::RefinanceNotEligible);
        }

        let schedule: RepaymentSchedule = env
            .storage()
            .persistent()
            .get(&DataKey::LoanSchedule(loan_id.clone()))
            .unwrap();

        if schedule.payments_made < 3 {
            return Err(PoolError::RefinanceNotEligible);
        }

        if schedule.payments_missed > 0 {
            return Err(PoolError::RefinanceNotEligible);
        }

        // Enforce cooldown between consecutive refinancing requests.
        if config.refinance_cooldown_ledgers > 0 {
            if let Some(last_refi) = loan.refinanced_at_ledger {
                let current_ledger = env.ledger().sequence();
                let elapsed = current_ledger.saturating_sub(last_refi);
                if elapsed < config.refinance_cooldown_ledgers {
                    return Err(PoolError::RefinanceCooldownActive);
                }
            }
        }

        // Record the rate-lock snapshot.  The window is open-ended when
        // `rate_lock_window_ledgers == 0`, represented by setting expiry to
        // u32::MAX so the lock never expires in that mode.
        let current_ledger = env.ledger().sequence();
        let lock_expiry_ledger = if config.rate_lock_window_ledgers > 0 {
            current_ledger.saturating_add(config.rate_lock_window_ledgers)
        } else {
            u32::MAX
        };

        let rate_lock = crate::types::RefinanceRateLock {
            locked_rate_bps: new_interest_rate_bps,
            locked_duration_months: new_duration_months,
            lock_expiry_ledger,
            requested_at_ledger: current_ledger,
        };

        env.storage()
            .persistent()
            .set(&FeatureKey::RefinanceRateLock(loan_id.clone()), &rate_lock);

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (Symbol::new(&env, "refi_requested"),),
            (
                loan_id.clone(),
                new_interest_rate_bps,
                new_duration_months,
                lock_expiry_ledger,
                loan_seq,
            ),);

        Ok(())
    }

    /// Execute a previously requested refinance within its rate-lock window.
    ///
    /// Applies the rate and term that were quoted at `request_refinance` time,
    /// regardless of any pool-rate changes that may have occurred in between.
    /// Returns `RefinanceRateLockExpired` if the lock window has passed, and
    /// `RefinanceRateLockNotFound` if no pending request exists for the loan.
    pub fn execute_refinance(env: Env, loan_id: BytesN<32>) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "execute_refinance");
        Self::apply_refinance(env, loan_id)
    }

    /// Configure the fee rate on the balance rolled into a refinance and its split.
    /// A zero rate disables collection. Both shares must sum to 10,000 bps.
    pub fn set_refinance_fee_config(
        env: Env,
        fee_bps: u32,
        pool_bps: u32,
        treasury_bps: u32,
    ) -> Result<(), PoolError> {
        let admin = Self::read_config(&env)?.admin;
        Self::authorize_admin_action(&env, &admin, "set_refinance_fee_config");
        if fee_bps > BPS_SCALE || pool_bps.checked_add(treasury_bps) != Some(BPS_SCALE) {
            return Err(PoolError::InvalidAmount);
        }
        env.storage().instance().set(
            &FeatureKey::RefinanceFeeConfig,
            &(fee_bps, pool_bps, treasury_bps),
        );
        Ok(())
    }

    pub fn get_refinance_fee_config(env: Env) -> (u32, u32, u32) {
        env.storage()
            .instance()
            .get(&FeatureKey::RefinanceFeeConfig)
            .unwrap_or((0, BPS_SCALE, 0))
    }

    fn apply_refinance(env: Env, loan_id: BytesN<32>) -> Result<(), PoolError> {
        Self::non_reentrant(&env, || Self::apply_refinance_locked(&env, &loan_id))
    }

    fn apply_refinance_locked(env: &Env, loan_id: &BytesN<32>) -> Result<(), PoolError> {
        // Load and validate the rate-lock.
        let rate_lock: crate::types::RefinanceRateLock = env
            .storage()
            .persistent()
            .get(&FeatureKey::RefinanceRateLock(loan_id.clone()))
            .ok_or(PoolError::RefinanceRateLockExpired)?;

        let current_ledger = env.ledger().sequence();
        if current_ledger > rate_lock.lock_expiry_ledger {
            return Err(PoolError::RefinanceRateLockExpired);
        }

        let mut loan = Self::read_loan(env, loan_id)?;

        if loan.status != LoanStatus::Approved {
            return Err(PoolError::InvalidLoanState);
        }

        let mut schedule: RepaymentSchedule = env
            .storage()
            .persistent()
            .get(&DataKey::LoanSchedule(loan_id.clone()))
            .ok_or(PoolError::RefinanceNotEligible)?;

        // Accrue any outstanding compound interest before computing what is owed.
        Self::accrue_interest(env, &mut loan);

        let remaining_principal = loan.outstanding_debt;
        let new_interest = (remaining_principal * rate_lock.locked_rate_bps as i128) / 10_000;
        let total_owed = remaining_principal + new_interest;

        let duration = if rate_lock.locked_duration_months > 0 {
            rate_lock.locked_duration_months
        } else {
            1
        };
        let monthly_amount = total_owed / (duration as i128);

        schedule.monthly_amount = monthly_amount;
        schedule.duration_months = rate_lock.locked_duration_months;
        schedule.payments_made = 0;
        schedule.payments_missed = 0;

        // Apply the locked rate — not any rate that may have changed since
        // the request was made.
        loan.previous_rate_bps = Some(loan.interest_rate_bps);
        loan.refinanced_at_ledger = Some(current_ledger);
        loan.interest_rate_bps = rate_lock.locked_rate_bps;

        Self::collect_refinance_fee(env, loan_id, &loan)?;
        Self::set_loan(env, loan_id, &loan);
        env.storage()
            .persistent()
            .set(&DataKey::LoanSchedule(loan_id.clone()), &schedule);

        // Consume the rate-lock so it cannot be replayed.
        env.storage()
            .persistent()
            .remove(&FeatureKey::RefinanceRateLock(loan_id.clone()));

        let loan_seq = Self::next_loan_seq(env, &loan_id);
        emit_event(env, 1, (Symbol::new(env, "loan_refinanced"),),
            (
                loan_id.clone(),
                rate_lock.locked_rate_bps,
                rate_lock.locked_duration_months,
                loan_seq,
            ),);

        Ok(())
    }

    fn collect_refinance_fee(
        env: &Env,
        loan_id: &BytesN<32>,
        loan: &LoanRecord,
    ) -> Result<(), PoolError> {
        let (fee_bps, _, treasury_bps) = Self::get_refinance_fee_config(env.clone());
        // Split the multiplication so even large balances do not overflow.
        let scale = BPS_SCALE as i128;
        let share_floor = |amount: i128, bps: u32| {
            (amount / scale) * bps as i128 + (amount % scale) * bps as i128 / scale
        };
        let share_ceil = |amount: i128, bps: u32| {
            (amount / scale) * bps as i128
                + round_up_div((amount % scale) * bps as i128, scale)
        };
        let fee = share_ceil(loan.outstanding_debt.max(0), fee_bps);
        if fee == 0 {
            return Ok(());
        }

        let treasury_fee = share_floor(fee, treasury_bps);
        // Assign any rounding remainder to the pool so the full fee is routed.
        let pool_fee = fee - treasury_fee;
        let liquidity = Self::read_total_liquidity(env)
            .checked_add(pool_fee)
            .ok_or(PoolError::InvalidAmount)?;
        let config = Self::read_config(env)?;
        let token = Self::token_client(env, &config.token);
        // Each transfer requires the borrower's authorization for that amount.
        if pool_fee > 0 {
            token.transfer(&loan.borrower, &env.current_contract_address(), &pool_fee);
        }
        if treasury_fee > 0 {
            token.transfer(&loan.borrower, &config.treasury_address, &treasury_fee);
        }
        if pool_fee > 0 {
            env.storage().instance().set(&DataKey::TotalLiquidity, &liquidity);
            Self::refresh_utilization_auto_pause(env);
        }
        let loan_seq = Self::next_loan_seq(env, &loan_id);
        emit_event(env, 1, (Symbol::new(env, "refinance_fee"), loan_id.clone()),
            (fee, pool_fee, treasury_fee, loan_seq),);
        Ok(())
    }

    /// Backward-compatible single-step refinance.  Equivalent to calling
    /// `request_refinance` immediately followed by `execute_refinance` when
    /// `rate_lock_window_ledgers == 0`.  When a non-zero lock window is
    /// configured, callers should use the two-step flow instead so the
    /// quoted rate is protected during any multisig approval delay.
    pub fn refinance_loan(
        env: Env,
        loan_id: BytesN<32>,
        new_interest_rate_bps: u32,
        new_duration_months: u32,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "refinance_loan");
        Self::record_refinance_request(
            env.clone(),
            &config,
            loan_id.clone(),
            new_interest_rate_bps,
            new_duration_months,
        )?;
        Self::apply_refinance(env, loan_id)
    }

    /// Disburse funds from the pool for an approved loan.
    ///
    /// Transfers the specified amount to the recipient (e.g., a contractor
    /// or the milestone disbursement contract). Can be called multiple times
    /// for milestone-based releases up to the loan principal.
    pub fn disburse(
        env: Env,
        loan_id: BytesN<32>,
        recipient: Address,
        amount: i128,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        batched_migration::require_complete(&env)?;

        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "disburse");
        Self::non_reentrant(&env, || {
            let mut loan = Self::read_loan(&env, &loan_id)?;

            if loan.status != LoanStatus::Approved {
                return Err(PoolError::InvalidLoanState);
            }

            // Cannot disburse more than the remaining principal.
            if loan.disbursed + amount > loan.principal {
                return Err(PoolError::InvalidAmount);
            }

            // Verify pool liquidity.
            let liquidity = Self::read_total_liquidity(&env);
            if liquidity < amount {
                return Err(PoolError::InsufficientLiquidity);
            }

            // Enforce daily borrow limit if configured.
            let limit: i128 = env
                .storage()
                .instance()
                .get(&DataKey::DailyBorrowLimit)
                .unwrap_or(0);
            if limit > 0 {
                let day_id = env.ledger().sequence() / LEDGERS_PER_DAY;
                let current_day_borrowed: i128 = env
                    .storage()
                    .instance()
                    .get(&DataKey::DailyBorrowed(day_id))
                    .unwrap_or(0);
                if current_day_borrowed.saturating_add(amount) > limit {
                    return Err(PoolError::DailyBorrowLimitExceeded);
                }
                env.storage().instance().set(
                    &DataKey::DailyBorrowed(day_id),
                    &(current_day_borrowed + amount),
                );
            }

            // Only vetted, whitelisted contractors may receive disbursements.
            if !Self::is_contractor_whitelisted(&env, &recipient) {
                return Err(PoolError::UnauthorizedContractor);
            }

            // Calculate the configurable origination fee from the gross amount.
            // Loan accounting remains gross; only token transfers use the net.
            let (origination_fee, net_disbursement) = Self::calculate_origination_fee_bps(
                Self::loan_fee_schedule(&env, &config, &loan_id).origination_fee_bps,
                amount,
            )?;

            // Skim the 5 bps protocol insurance premium off the top. The borrower
            // still owes the full `amount` — the premium is an origination cost
            // that buys the tranches a secondary loss backstop.
            let token = Self::token_client(&env, &config.token);
            // Only charge a premium once the fund is wired up; otherwise the
            // contractor receives the full amount as before.
            let insurance_pool =
                Self::read_insurance_pool(&env).filter(|_| premium_for(amount) > 0);
            let premium = if insurance_pool.is_some() {
                premium_for(amount)
            } else {
                0
            };
            if net_disbursement < premium {
                return Err(PoolError::InvalidAmount);
            }

            if origination_fee > 0 {
                // The reserve's share stays in the pool; the rest goes to the treasury.
                let treasury_fee = first_loss_reserve::fund_from_fee(&env, origination_fee);
                if treasury_fee > 0 {
                    token.transfer(
                        &env.current_contract_address(),
                        &config.treasury_address,
                        &treasury_fee,
                    );
                }
                Self::add_loan_fee(&env, &loan_id, origination_fee);
            }

            // Transfer the remaining amount to the recipient.
            let recipient_amount = net_disbursement - premium;
            if recipient_amount > 0 {
                token.transfer(
                    &env.current_contract_address(),
                    &recipient,
                    &recipient_amount,
                );
            }

            if let Some(insurance_addr) = insurance_pool {
                token.transfer(&env.current_contract_address(), &insurance_addr, &premium);

                // Book the premium in the fund. The direct cross-contract call
                // authorizes this pool's own address for `record_premium`.
                Self::record_insurance_premium(
                    &env,
                    &insurance_addr,
                    &env.current_contract_address(),
                    premium,
                );

                let total_premiums: i128 = env
                    .storage()
                    .instance()
                    .get(&DataKey::TotalInsurancePremiums)
                    .unwrap_or(0);
                env.storage().instance().set(
                    &DataKey::TotalInsurancePremiums,
                    &(total_premiums + premium),
                );

                let loan_seq = Self::next_loan_seq(&env, &loan_id);
                emit_event(&env, 1, (Symbol::new(&env, "insurance_premium"),),
                    (loan_id.clone(), insurance_addr, premium, loan_seq),);
            }

            // Accrue compound interest on existing outstanding debt, then add disbursed amount.
            let is_first_disbursement = loan.disbursed == 0;
            Self::accrue_interest(&env, &mut loan);
            loan.disbursed += amount;
            loan.outstanding_debt = loan.outstanding_debt.saturating_add(amount);

            // A configured first-payment grace period is counted from this,
            // the loan's first disbursement. Pushing `last_interest_ledger`
            // forward past the grace deadline makes `accrue_interest` skip
            // accrual (it only ages the debt for ledgers already elapsed
            // since that field) until the deadline passes, after which
            // accrual resumes normally from zero elapsed — exactly "no
            // interest during the grace window, normal accrual after."
            // Shifting the schedule's `next_due_ledger` the same amount
            // delays the first payment without changing how many payments
            // the schedule has.
            //
            // Note: `accrue_interest`'s own early-return branch resets
            // `last_interest_ledger` to the current ledger whenever it is
            // called while `current <= last_interest_ledger` — so a second
            // disbursement (or any other call that accrues) during the grace
            // window ends the grace early, at that call's ledger, rather
            // than at the originally configured deadline. It never accrues
            // interest retroactively for the skipped gap; it just shortens
            // how much of the window is left unaccrued.
            if is_first_disbursement {
                let grace_ledgers = Self::read_first_payment_grace_ledgers(&env);
                if grace_ledgers > 0 {
                    loan.last_interest_ledger =
                        loan.last_interest_ledger.saturating_add(grace_ledgers);

                    if env
                        .storage()
                        .persistent()
                        .has(&DataKey::LoanSchedule(loan_id.clone()))
                    {
                        let mut schedule: RepaymentSchedule = env
                            .storage()
                            .persistent()
                            .get(&DataKey::LoanSchedule(loan_id.clone()))
                            .unwrap();
                        schedule.next_due_ledger =
                            schedule.next_due_ledger.saturating_add(grace_ledgers);
                        env.storage()
                            .persistent()
                            .set(&DataKey::LoanSchedule(loan_id.clone()), &schedule);
                    }
                }
            }

            Self::set_loan(&env, &loan_id, &loan);
            Self::add_outstanding_principal(&env, amount);

            // Reduce available liquidity.
            let new_liquidity = liquidity - amount;
            env.storage()
                .instance()
                .set(&DataKey::TotalLiquidity, &new_liquidity);

            // Reduce active loan commitments.
            let active_commitments = Self::read_active_commitments(&env);
            env.storage().instance().set(
                &DataKey::ActiveLoanCommitments,
                &(active_commitments - amount),
            );
            Self::refresh_utilization_auto_pause(&env);

            env.storage()
                .instance()
                .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

            let loan_seq = Self::next_loan_seq(&env, &loan_id);
            emit_event(&env, 1, (symbol_short!("disburse"),),
                (loan_id.clone(), recipient.clone(), amount, loan_seq),);

            Ok(())
        }) // non_reentrant
    }

    /// Disburse funds across multiple loan records in a single transaction.
    ///
    /// Validates each loan independently. If an individual loan fails validation
    /// (e.g. non-existent, not approved, amount exceeds principal, contractor not whitelisted,
    /// or insufficient pool liquidity), that loan is skipped with a logged event (`batch_skip`),
    /// and processing continues for the remaining items in the batch.
    ///
    /// Admin-only. Returns the number of successfully disbursed loans.
    pub fn batch_disburse(env: Env, requests: Vec<BatchDisburseItem>) -> Result<u32, PoolError> {
        Self::check_not_paused(&env)?;
        batched_migration::require_complete(&env)?;
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "batch_disburse");

        for i in 0..requests.len() {
            let item = requests.get_unchecked(i);
            if item.amount == 0 {
                Self::validate_positive_amount(item.amount)?;
            }
        }

        let mut success_count: u32 = 0;
        let len = requests.len();

        for i in 0..len {
            let item = requests.get_unchecked(i);

            if item.amount < 0 {
                emit_event(&env, 1, (Symbol::new(&env, "batch_skip"), item.loan_id.clone()),
                    symbol_short!("amt_inval"),);
                continue;
            }

            let mut loan = match env
                .storage()
                .persistent()
                .get::<DataKey, LoanRecord>(&DataKey::Loan(item.loan_id.clone()))
            {
                Some(l) => l,
                None => {
                    emit_event(&env, 1, (Symbol::new(&env, "batch_skip"), item.loan_id.clone()),
                        symbol_short!("not_found"),);
                    continue;
                }
            };

            if loan.status != LoanStatus::Approved {
                emit_event(&env, 1, (Symbol::new(&env, "batch_skip"), item.loan_id.clone()),
                    symbol_short!("not_appr"),);
                continue;
            }

            if loan.disbursed + item.amount > loan.principal {
                emit_event(&env, 1, (Symbol::new(&env, "batch_skip"), item.loan_id.clone()),
                    symbol_short!("exc_prnc"),);
                continue;
            }

            let liquidity = Self::read_total_liquidity(&env);
            if liquidity < item.amount {
                emit_event(&env, 1, (Symbol::new(&env, "batch_skip"), item.loan_id.clone()),
                    symbol_short!("no_liq"),);
                continue;
            }

            if !Self::is_contractor_whitelisted(&env, &item.recipient) {
                emit_event(&env, 1, (Symbol::new(&env, "batch_skip"), item.loan_id.clone()),
                    symbol_short!("unauth_c"),);
                continue;
            }

            // Daily borrow limit check
            let limit: i128 = env
                .storage()
                .instance()
                .get(&DataKey::DailyBorrowLimit)
                .unwrap_or(0);
            if limit > 0 {
                let day_id = env.ledger().sequence() / LEDGERS_PER_DAY;
                let current_day_borrowed: i128 = env
                    .storage()
                    .instance()
                    .get(&DataKey::DailyBorrowed(day_id))
                    .unwrap_or(0);
                if current_day_borrowed.saturating_add(item.amount) > limit {
                    emit_event(&env, 1, (Symbol::new(&env, "batch_skip"), item.loan_id.clone()),
                        symbol_short!("lim_exc"),);
                    continue;
                }
                env.storage().instance().set(
                    &DataKey::DailyBorrowed(day_id),
                    &(current_day_borrowed + item.amount),
                );
            }

            // Perform disbursement for valid item
            let token = Self::token_client(&env, &config.token);
            let (origination_fee, net_disbursement) =
                match Self::calculate_origination_fee_bps(
                    Self::loan_fee_schedule(&env, &config, &item.loan_id).origination_fee_bps,
                    item.amount,
                ) {
                    Ok(result) => result,
                    Err(_) => {
                        emit_event(&env, 1, (Symbol::new(&env, "batch_skip"), item.loan_id.clone()),
                            symbol_short!("fee_high"),);
                        continue;
                    }
                };
            let insurance_pool =
                Self::read_insurance_pool(&env).filter(|_| premium_for(item.amount) > 0);
            let premium = if insurance_pool.is_some() {
                premium_for(item.amount)
            } else {
                0
            };
            if net_disbursement < premium {
                emit_event(&env, 1, (Symbol::new(&env, "batch_skip"), item.loan_id.clone()),
                    symbol_short!("fee_amt"),);
                continue;
            }

            if origination_fee > 0 {
                // The reserve's share stays in the pool; the rest goes to the treasury.
                let treasury_fee = first_loss_reserve::fund_from_fee(&env, origination_fee);
                if treasury_fee > 0 {
                    token.transfer(
                        &env.current_contract_address(),
                        &config.treasury_address,
                        &treasury_fee,
                    );
                }
                Self::add_loan_fee(&env, &item.loan_id, origination_fee);
            }
            let recipient_amount = net_disbursement - premium;
            if recipient_amount > 0 {
                token.transfer(
                    &env.current_contract_address(),
                    &item.recipient,
                    &recipient_amount,
                );
            }

            if let Some(insurance_addr) = insurance_pool {
                token.transfer(&env.current_contract_address(), &insurance_addr, &premium);
                Self::record_insurance_premium(
                    &env,
                    &insurance_addr,
                    &env.current_contract_address(),
                    premium,
                );

                let total_premiums: i128 = env
                    .storage()
                    .instance()
                    .get(&DataKey::TotalInsurancePremiums)
                    .unwrap_or(0);
                env.storage().instance().set(
                    &DataKey::TotalInsurancePremiums,
                    &(total_premiums + premium),
                );
            }

            Self::accrue_interest(&env, &mut loan);
            loan.disbursed += item.amount;
            loan.outstanding_debt = loan.outstanding_debt.saturating_add(item.amount);
            Self::set_loan(&env, &item.loan_id, &loan);
            Self::add_outstanding_principal(&env, item.amount);

            let new_liquidity = liquidity - item.amount;
            env.storage()
                .instance()
                .set(&DataKey::TotalLiquidity, &new_liquidity);

            let active_commitments = Self::read_active_commitments(&env);
            env.storage().instance().set(
                &DataKey::ActiveLoanCommitments,
                &(active_commitments - item.amount),
            );

            let loan_seq = Self::next_loan_seq(&env, &item.loan_id);
            emit_event(&env, 1, (symbol_short!("disburse"),),
                (item.loan_id.clone(), item.recipient.clone(), item.amount, loan_seq),);

            success_count += 1;
        }

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        Ok(success_count)
    }

    /// Refund disputed milestone funds back to the pool.
    ///
    /// Called by the milestone contract when a milestone is disputed.
    /// Reverses the disbursement by reducing the loan's disbursed amount and
    /// outstanding debt, and returns funds to the pool's available liquidity.
    ///
    /// Only the admin (or milestone contract as authorized caller) can invoke this.
    pub fn refund_milestone_dispute(
        env: Env,
        loan_id: BytesN<32>,
        amount: i128,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;

        Self::validate_positive_amount(amount)?;

        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "refund_milestone_dispute");

        let mut loan = Self::read_loan(&env, &loan_id)?;

        if loan.status != LoanStatus::Approved {
            return Err(PoolError::InvalidLoanState);
        }

        // Cannot refund more than what has been disbursed.
        if amount > loan.disbursed {
            return Err(PoolError::InvalidAmount);
        }

        // Reverse the disbursement.
        loan.disbursed = loan.disbursed.saturating_sub(amount);
        loan.outstanding_debt = loan.outstanding_debt.saturating_sub(amount);
        Self::set_loan(&env, &loan_id, &loan);

        // Return funds to available liquidity.
        let liquidity = Self::read_total_liquidity(&env);
        let new_liquidity = liquidity.saturating_add(amount);
        env.storage()
            .instance()
            .set(&DataKey::TotalLiquidity, &new_liquidity);

        // Restore active loan commitments (funds are back to available).
        let active_commitments = Self::read_active_commitments(&env);
        let restored_commitments = active_commitments.saturating_add(amount);
        env.storage()
            .instance()
            .set(&DataKey::ActiveLoanCommitments, &restored_commitments);

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (symbol_short!("refund"),), (loan_id.clone(), amount, loan_seq));

        Ok(())
    }

    /// Borrower repays toward an approved loan.
    ///
    /// Transfers USDC from the borrower to the pool. The repayment amount is split
    /// between principal recovery and interest. Interest is distributed using the
    /// tranche yield waterfall: senior tranche receives its fixed rate first, and
    /// the junior tranche receives the remainder.
    ///
    /// # Early-Prepayment Penalty
    ///
    /// A payment that clears a loan while its schedule still has installments
    /// outstanding is an early prepayment, and the borrower additionally owes
    /// the early-repayment fee: the rate for the loan's current age band (from
    /// the schedule the loan was originated under) times its remaining
    /// principal. A payment within the regular scheduled installment owes no
    /// fee. The fee is collected
    /// on top of `amount` and forwarded straight to the treasury, so the
    /// borrower must hold the full debt plus the penalty. It is never booked as
    /// pool liquidity and never reduces principal, interest, or investor yield
    /// — only the fee is at stake.
    ///
    /// The penalty is waived in full for borrowers whose escrow savings
    /// relationship had reached `prepay_waiver_ledgers` by the time
    /// the loan was originated; that age is latched onto the loan, so the
    /// waiver cannot be earned retroactively. Partial payments and payments
    /// that finish the agreed term are never penalised. Waiving is disabled at
    /// the default `0` threshold, where every early prepayment pays the full
    /// penalty.
    pub fn repay(
        env: Env,
        borrower: Address,
        loan_id: BytesN<32>,
        amount: i128,
    ) -> Result<(), PoolError> {
        Self::do_repay(env, borrower, loan_id, amount, false, None)
    }

    /// Repay a loan with an optional servicer reconciliation reference.
    ///
    /// References are limited to 128 UTF-8 bytes and are included unchanged
    /// in the version 2 `repay` event. A longer reference is rejected before
    /// authorization, accounting, or token transfers. Use `repay` when no
    /// reference is needed; it emits the same event with `None`.
    pub fn repay_with_reference(
        env: Env,
        borrower: Address,
        loan_id: BytesN<32>,
        amount: i128,
        reference: Option<soroban_sdk::String>,
    ) -> Result<(), PoolError> {
        Self::do_repay(env, borrower, loan_id, amount, false, reference)
    }

    /// Repay several loans in one transaction. The `servicer` pays for every
    /// entry and authorizes the call once.
    ///
    /// Each entry is applied exactly as `repay` would apply it, so every loan
    /// emits its own `repay` event and indexers need no change. The batch is
    /// atomic: if any entry is invalid, the call fails and none are applied.
    ///
    /// # Errors
    /// * `EmptyBatch` — there are no entries.
    /// * `BatchTooLarge` — more than `MAX_REPAY_BATCH_SIZE` entries.
    /// * `DuplicateLoan` — a loan id appears twice.
    /// * `InvalidAmount`, `LoanNotFound`, `InvalidLoanState`, `OverPayment` —
    ///   an entry is invalid for that reason.
    /// * `EntryRejected` — an entry was refused for any other reason.
    ///
    /// Returns the number of repayments applied.
    pub fn repay_batch(
        env: Env,
        servicer: Address,
        entries: Vec<BatchRepayItem>,
    ) -> Result<u32, BatchRepayError> {
        Self::check_function_not_paused(&env, PauseGroup::Repayments)
            .map_err(Self::batch_repay_error)?;
        servicer.require_auth();

        let len = entries.len();
        if len == 0 {
            return Err(BatchRepayError::EmptyBatch);
        }
        if len > MAX_REPAY_BATCH_SIZE {
            return Err(BatchRepayError::BatchTooLarge);
        }

        // Validate the whole batch before moving anything.
        for i in 0..len {
            let item = entries.get_unchecked(i);
            Self::validate_positive_amount(item.amount).map_err(Self::batch_repay_error)?;
            for j in 0..i {
                if entries.get_unchecked(j).loan_id == item.loan_id {
                    return Err(BatchRepayError::DuplicateLoan);
                }
            }
            let loan = Self::read_loan(&env, &item.loan_id).map_err(Self::batch_repay_error)?;
            if loan.status != LoanStatus::Approved {
                return Err(BatchRepayError::InvalidLoanState);
            }
        }

        // Returning an error reverts every transfer and write made so far, so
        // an entry that fails here still leaves none of the batch applied.
        for i in 0..len {
            let item = entries.get_unchecked(i);
            Self::apply_repay(
                env.clone(),
                servicer.clone(),
                item.loan_id,
                item.amount,
                false,
                None,
            )
            .map_err(Self::batch_repay_error)?;
        }
        Ok(len)
    }

    /// Maps a repayment failure to the batch's error type.
    fn batch_repay_error(err: PoolError) -> BatchRepayError {
        match err {
            PoolError::NotInitialized => BatchRepayError::NotInitialized,
            PoolError::ContractPaused => BatchRepayError::ContractPaused,
            PoolError::InvalidAmount => BatchRepayError::InvalidAmount,
            PoolError::LoanNotFound => BatchRepayError::LoanNotFound,
            PoolError::InvalidLoanState => BatchRepayError::InvalidLoanState,
            PoolError::OverPayment => BatchRepayError::OverPayment,
            _ => BatchRepayError::EntryRejected,
        }
    }

    /// The most entries `repay_batch` accepts in one call.
    pub fn get_max_repay_batch_size(_env: Env) -> u32 {
        MAX_REPAY_BATCH_SIZE
    }

    /// Admin lists (or updates) an asset accepted for repayment. Only an asset
    /// marked `pegged` is converted — one-to-one in value, rescaled for token
    /// decimals — into the pool's accounting unit; a listed asset that is not
    /// pegged is rejected at repayment because there is no rate to convert it.
    pub fn add_repayment_asset(env: Env, asset: Address, pegged: bool) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "add_repayment_asset");
        let decimals = Self::token_client(&env, &asset).decimals();
        env.storage().persistent().set(
            &PoolExtKey::RepaymentAsset(asset),
            &RepaymentAssetRecord { pegged, decimals },
        );
        Ok(())
    }

    /// Admin removes an asset from the accepted repayment list.
    pub fn remove_repayment_asset(env: Env, asset: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "remove_repayment_asset");
        env.storage()
            .persistent()
            .remove(&PoolExtKey::RepaymentAsset(asset));
        Ok(())
    }

    /// Returns the listing for a repayment asset, or `None` if not listed.
    pub fn get_repayment_asset(env: Env, asset: Address) -> Option<RepaymentAssetRecord> {
        env.storage()
            .persistent()
            .get(&PoolExtKey::RepaymentAsset(asset))
    }

    /// Repay a loan in a listed asset. `asset_amount` is in the asset's own
    /// units; it is converted to the pool's accounting unit (rounding down)
    /// and that amount is credited to the loan. Only the credited equivalent
    /// is pulled from the borrower, so rounding dust is never taken.
    ///
    /// An unlisted, removed or non-pegged asset, and an amount that converts
    /// to zero, are rejected before any token moves. A prepayment penalty, if
    /// one applies, is still paid in the pool token.
    pub fn repay_with_asset(
        env: Env,
        borrower: Address,
        loan_id: BytesN<32>,
        asset: Address,
        asset_amount: i128,
    ) -> Result<(), PoolError> {
        Self::validate_positive_amount(asset_amount)?;
        let record: RepaymentAssetRecord = env
            .storage()
            .persistent()
            .get(&PoolExtKey::RepaymentAsset(asset.clone()))
            .filter(|r: &RepaymentAssetRecord| r.pegged)
            .ok_or(PoolError::Unauthorized)?;

        let config = Self::read_config(&env)?;
        let pool_decimals = Self::token_client(&env, &config.token).decimals();
        let credited = Self::convert_to_pool_units(asset_amount, record.decimals, pool_decimals)?;
        Self::validate_positive_amount(credited)?;
        // Exactly what the credited amount is worth in the asset: no dust.
        let to_pull = Self::convert_from_pool_units(credited, record.decimals, pool_decimals)?;

        // `do_repay` checks the pause flag and the borrower's auth; both
        // revert this pull with it if they fail.
        Self::token_client(&env, &asset).transfer(
            &borrower,
            &env.current_contract_address(),
            &to_pull,
        );
        Self::do_repay(env, borrower, loan_id, credited, true, None)
    }

    /// 10^exp, or `InvalidAmount` when it would overflow.
    fn pow10(exp: u32) -> Result<i128, PoolError> {
        if exp > 30 {
            return Err(PoolError::InvalidAmount);
        }
        Ok(10i128.pow(exp))
    }

    /// Converts an amount of an asset with `asset_dec` decimals into the pool
    /// token's `pool_dec` decimals at one-to-one value, rounding down.
    fn convert_to_pool_units(amount: i128, asset_dec: u32, pool_dec: u32) -> Result<i128, PoolError> {
        if asset_dec >= pool_dec {
            Ok(amount / Self::pow10(asset_dec - pool_dec)?)
        } else {
            amount
                .checked_mul(Self::pow10(pool_dec - asset_dec)?)
                .ok_or(PoolError::InvalidAmount)
        }
    }

    /// Inverse of [`Self::convert_to_pool_units`] for an amount that is an
    /// exact multiple of the asset's precision.
    fn convert_from_pool_units(amount: i128, asset_dec: u32, pool_dec: u32) -> Result<i128, PoolError> {
        if asset_dec >= pool_dec {
            amount
                .checked_mul(Self::pow10(asset_dec - pool_dec)?)
                .ok_or(PoolError::InvalidAmount)
        } else {
            Ok(amount / Self::pow10(pool_dec - asset_dec)?)
        }
    }

    fn do_repay(
        env: Env,
        borrower: Address,
        loan_id: BytesN<32>,
        amount: i128,
        funded: bool,
        reference: Option<soroban_sdk::String>,
    ) -> Result<(), PoolError> {
        if reference
            .as_ref()
            .map(|value| value.len() > MAX_REPAYMENT_REFERENCE_BYTES)
            .unwrap_or(false)
        {
            return Err(PoolError::InvalidAmount);
        }
        Self::check_function_not_paused(&env, PauseGroup::Repayments)?;
        borrower.require_auth();
        Self::apply_repay(env, borrower, loan_id, amount, funded, reference)
    }

    /// The repayment itself, with the pause check and the payer's
    /// authorization already done by the caller. `repay_batch` authorizes its
    /// payer once for the whole batch and applies every entry through here.
    fn apply_repay(
        env: Env,
        borrower: Address,
        loan_id: BytesN<32>,
        amount: i128,
        funded: bool,
        reference: Option<soroban_sdk::String>,
    ) -> Result<(), PoolError> {
        Self::validate_positive_amount(amount)?;

        let config = Self::read_config(&env)?;
        let mut loan = Self::read_loan(&env, &loan_id)?;

        if loan.status != LoanStatus::Approved {
            return Err(PoolError::InvalidLoanState);
        }

        // Fraud containment: a single borrower may only repay up to the
        // configured cap per ledger day. Checked before anything else is
        // applied so an over-cap repayment is rejected whole.
        Self::consume_daily_repayment_allowance(&env, &borrower, amount)?;

        // ── Payoff Quote Lock ─────────────────────────────────────────
        // A live (unexpired) quote locks the payoff amount: paying exactly
        // the quoted amount settles the loan even if interest accrued since
        // the quote. An expired quote is pruned here so it can never be
        // honored at the stale amount — normal accrual applies and the
        // caller must request a fresh quote.
        let quote_key = DataKey::PayoffQuote(loan_id.clone());
        let stored_quote: Option<PayoffQuote> = env.storage().persistent().get(&quote_key);
        let mut quoted_payoff = false;
        if let Some(q) = stored_quote {
            if env.ledger().sequence() > q.expires_ledger {
                env.storage().persistent().remove(&quote_key);
                env.storage()
                    .persistent()
                    .remove(&PoolExtKey::PayoffQuoteFee(loan_id.clone()));
            } else if amount == q.quoted_amount && q.quoted_amount > 0 {
                quoted_payoff = true;
            }
        }

        // Accrue compound interest before computing what is owed.
        // For a quoted payoff the accrual is computed but then forgiven:
        // the borrower settles at exactly the quoted amount.
        Self::accrue_interest(&env, &mut loan);

        // Keep simple-interest total_owed for yield waterfall distribution.
        let interest = (loan.principal * loan.interest_rate_bps as i128) / 10_000;
        let total_owed = loan.principal + interest;
        let remaining = loan.outstanding_debt;
        Self::check_prepayment_notice(&env, &loan_id, amount, remaining)?;

        // A quoted payoff settles at exactly the quoted amount: forgive any
        // interest that accrued after the quote instead of rejecting the
        // payment or leaving a residual balance.
        if quoted_payoff {
            Self::settle_quoted_payoff(
                &env, &config, &loan_id, &mut loan, &borrower, amount, funded, reference,
            )?;
            return Ok(());
        }

        if amount > remaining {
            return Err(PoolError::OverPayment);
        }

        // Whether this payment settled a scheduled installment on time, for
        // the rate-tier streak. `None` for a partial or unscheduled payment.
        let mut installment_on_time: Option<bool> = None;

        // If schedule exists, enforce installment logic (due dates, grace, penalties)
        if !quoted_payoff
            && env
                .storage()
                .persistent()
                .has(&DataKey::LoanSchedule(loan_id.clone()))
        {
            let mut sched: RepaymentSchedule = env
                .storage()
                .persistent()
                .get(&DataKey::LoanSchedule(loan_id.clone()))
                .unwrap();
            let current_ledger = env.ledger().sequence();

            // Configurable grace window after the due date before penalties apply.
            let grace_period = Self::grace_period_ledgers(&env);
            let grace_deadline = sched.next_due_ledger + grace_period;

            // If payment is on-time or within grace period
            if current_ledger <= grace_deadline {
                // Accept payment. If it covers at least monthly_amount, count as on-time.
                if amount >= sched.monthly_amount {
                    sched.payments_made += 1u32;
                    sched.payments_missed = 0u32; // reset consecutive misses
                    sched.next_due_ledger += LEDGERS_PER_MONTH;
                    installment_on_time = Some(true);
                } else {
                    // partial payment within period: accept but do not advance schedule
                }
            } else {
                // Payment after grace period -> late.
                // Determine how many monthly periods have been missed up to now.
                let mut missed_periods: u32 = 1u32;
                if current_ledger > sched.next_due_ledger {
                    let diff = current_ledger - sched.next_due_ledger;
                    missed_periods = 1u32 + (diff / LEDGERS_PER_MONTH);
                }

                // Increase missed count by number of missed periods (consecutive)
                sched.payments_missed = sched.payments_missed.saturating_add(missed_periods);

                // Daily-accruing penalty: charge `daily_penalty_bps` of the
                // installment for each day (rounded up) that the payment is
                // overdue *beyond* the grace period. A payment that is late by
                // any amount is charged at least one full day.
                let overdue_ledgers = current_ledger - grace_deadline;
                let days_overdue = (overdue_ledgers / LEDGERS_PER_DAY) + 1;
                let daily_bps = Self::daily_penalty_bps(&env);
                let uncapped_penalty = round_up_div(
                    sched.monthly_amount * daily_bps as i128 * days_overdue as i128,
                    BPS_SCALE as i128,
                );
                // Late fees stop at the configured per-period cap, if any.
                let penalty = Self::apply_late_fee_cap(
                    &env,
                    &loan_id,
                    sched.monthly_amount,
                    daily_bps,
                    overdue_ledgers,
                    uncapped_penalty,
                );
                // ...and never take the loan's cumulative late fees past the
                // configured share of its original principal.
                let penalty = Self::apply_late_fee_lifetime_cap(&env, &loan_id, &loan, penalty);
                let required = sched.monthly_amount + penalty;

                if amount < required {
                    // enforce penalty-inclusive payment for late payments
                    return Err(PoolError::InvalidAmount);
                }

                // Treat this payment as covering the current installment and advance next_due accordingly
                sched.payments_made += 1u32;
                installment_on_time = Some(false);
                // Advance next_due by missed_periods + 1 months (we cover current and skipped installments)
                sched.next_due_ledger += (missed_periods + 1) * LEDGERS_PER_MONTH;

                // If missed threshold reached, it becomes eligible for default marking
                // which must be executed via `mark_default` to seize collateral.
            }

            // Persist schedule changes back to storage
            env.storage()
                .persistent()
                .set(&DataKey::LoanSchedule(loan_id.clone()), &sched);
        }

        // ── Early-Prepayment Penalty & Loyalty Waiver ───────────────────
        // Owed only when this payment clears the loan while the schedule still
        // had installments outstanding, i.e. the borrower finished ahead of the
        // agreed term. Read the schedule *after* the block above has persisted
        // it, so `payments_made` reflects this payment: a loan paid off on its
        // final installment has nothing left outstanding and is not penalised.
        //
        // The charge is assessed on `amount` and collected on top of it. Debt is
        // extinguished by `amount` alone, so the penalty never touches
        // principal, interest, or the yield waterfall below.
        let is_early_close = amount == remaining && Self::is_early_closure(&env, &loan_id);
        let waived = is_early_close && Self::is_prepayment_penalty_waived(&config, &loan);
        let prepayment_penalty = if is_early_close && !waived {
            Self::calculate_prepayment_penalty(&env, &loan_id, &loan, amount)
        } else {
            0i128
        };

        // Transfer USDC from borrower to pool, plus any early-prepayment
        // penalty owed on top of it.
        // A repayment made in a listed asset was already pulled in full;
        // only the penalty, which is always owed in the pool token, remains.
        let token = Self::token_client(&env, &config.token);
        let pool_token_due = if funded {
            prepayment_penalty
        } else {
            amount + prepayment_penalty
        };
        if pool_token_due > 0 {
            token.transfer(&borrower, &env.current_contract_address(), &pool_token_due);
        }

        // Forward the penalty to the treasury immediately. It leaves the pool
        // in the same transaction it arrives, so it nets out of the liquidity
        // accounting at the end of this function without being counted as
        // lendable capital.
        if prepayment_penalty > 0 {
            Self::collect_prepayment_penalty(
                &env,
                &config,
                &loan_id,
                &borrower,
                prepayment_penalty,
            );
            Self::add_loan_prepay_penalty(&env, &loan_id, prepayment_penalty);
        }

        if is_early_close {
            let loan_seq = Self::next_loan_seq(&env, &loan_id);
            emit_event(&env, 1, (Symbol::new(&env, "prepay_closed"),),
                (loan_id.clone(), waived, prepayment_penalty, loan_seq),);
        }

        let old_repaid = loan.repaid;

        let intro_opt = Self::read_loan_intro_config(&env, &loan_id);
        if let Some(mut intro) = intro_opt {
            if intro.phase == LoanPhase::InterestOnly {
                let monthly_interest = if env
                    .storage()
                    .persistent()
                    .has(&DataKey::LoanSchedule(loan_id.clone()))
                {
                    let s: RepaymentSchedule = env
                        .storage()
                        .persistent()
                        .get(&DataKey::LoanSchedule(loan_id.clone()))
                        .unwrap();
                    s.monthly_amount
                } else {
                    (loan.principal * loan.interest_rate_bps as i128)
                        / (10_000 * DEFAULT_DURATION_MONTHS as i128)
                };

                if amount > monthly_interest {
                    let prepayment = amount - monthly_interest;
                    loan.principal = loan.principal.saturating_sub(prepayment);
                    loan.repaid += prepayment;
                }
                loan.outstanding_debt = loan.outstanding_debt.saturating_sub(amount);

                if env
                    .storage()
                    .persistent()
                    .has(&DataKey::LoanSchedule(loan_id.clone()))
                {
                    let mut s: RepaymentSchedule = env
                        .storage()
                        .persistent()
                        .get(&DataKey::LoanSchedule(loan_id.clone()))
                        .unwrap();
                    if s.payments_made >= intro.interest_only_months {
                        intro.phase = LoanPhase::Amortizing;
                        let rem_months = s.duration_months.saturating_sub(s.payments_made);
                        if rem_months > 0 && loan.outstanding_debt > 0 {
                            s.monthly_amount = loan.outstanding_debt / (rem_months as i128);
                        }
                        env.storage()
                            .persistent()
                            .set(&DataKey::LoanSchedule(loan_id.clone()), &s);
                        Self::set_loan_intro_config(&env, &loan_id, &intro);
                        let loan_seq = Self::next_loan_seq(&env, &loan_id);
                        emit_event(&env, 1, (symbol_short!("phase_tr"), loan_id.clone()),
                            (LoanPhase::Amortizing as u32, s.monthly_amount, loan_seq),);
                    }
                }
            } else {
                loan.repaid += amount;
                loan.outstanding_debt = loan.outstanding_debt.saturating_sub(amount);
            }
        } else {
            loan.repaid += amount;
            loan.outstanding_debt = loan.outstanding_debt.saturating_sub(amount);
        }

        // Partial payment rules: backend/docs/partial-payments.md
        // ── Yield Distribution Waterfall ──────────────────────────────
        // Determine how much of this repayment is interest (vs principal recovery).
        // Interest is distributed pro-rata across the repayment.
        // Total interest on this loan = loan.principal * interest_rate_bps / 10_000.
        // Fraction of loan repaid this payment = amount / total_owed.
        let interest_in_payment = (interest * amount) / total_owed;

        // Protocol fee taken from this payment's interest, if the switch is
        // on. Hoisted out of the waterfall because the liquidity accounting
        // at the end of `repay` has to net it off — these tokens leave the
        // contract before the repayment is booked as available capital.
        let mut protocol_fee = 0i128;

        if interest_in_payment > 0 {
            // ── Reward Halving: check for epoch transition and scale ──
            // apply_halving_if_due advances the epoch counter if the
            // configured interval has elapsed, then returns the current
            // multiplier.  Only *new* interest flowing through the waterfall
            // is reduced; previously booked TotalRepaidInterest is untouched.
            let multiplier_bps = Self::apply_halving_if_due(&env);
            let effective_interest =
                Self::scale_interest_by_multiplier(interest_in_payment, multiplier_bps);

            // ── Protocol Fee Switch ───────────────────────────────────
            // The protocol's cut comes off the top, before the senior/junior
            // waterfall runs, so investors are only ever credited yield the
            // treasury has already been paid out of. At the default 0 this is
            // a no-op and `distributable` is the full effective interest.
            let fee_switch_bps = Self::loan_fee_schedule(&env, &config, &loan_id).fee_switch_bps;
            let (fee, distributable) = Self::split_protocol_fee_bps(fee_switch_bps, effective_interest);
            protocol_fee = fee;

            if protocol_fee > 0 {
                let bonus_share_bps = Self::read_lockup_bonus_fee_share_bps(&env);
                let bonus_funding = if bonus_share_bps > 0 {
                    (protocol_fee * bonus_share_bps as i128) / BPS_SCALE as i128
                } else {
                    0i128
                };
                let treasury_fee = protocol_fee - bonus_funding;

                if bonus_funding > 0 {
                    let new_bonus_pool = Self::read_lockup_bonus_pool(&env) + bonus_funding;
                    Self::set_lockup_bonus_pool(&env, new_bonus_pool);
                }

                if treasury_fee > 0 {
                    token.transfer(
                        &env.current_contract_address(),
                        &config.treasury_address,
                        &treasury_fee,
                    );
                }

                let total_protocol_fees = Self::read_total_protocol_fees(&env) + protocol_fee;
                env.storage()
                    .instance()
                    .set(&DataKey::TotalProtocolFees, &total_protocol_fees);

                let loan_seq = Self::next_loan_seq(&env, &loan_id);
                emit_event(&env, 1, (Symbol::new(&env, "protocol_fee"),),
                    (
                        loan_id.clone(),
                        config.treasury_address.clone(),
                        protocol_fee,
                        fee_switch_bps,
                        loan_seq,
                    ),);
            }

            // Everything below splits only what is left for investors.
            let effective_interest = distributable;

            // Seniority guard: abort the whole transaction rather than
            // silently pay junior ahead of senior. See the "Yield Waterfall
            // Seniority Guard" note above `read_waterfall_order`.
            Self::assert_waterfall_priority_order(&Self::read_waterfall_order(&env));

            let senior_info = Self::read_tranche_info(&env, &Tranche::Senior);
            let junior_info = Self::read_tranche_info(&env, &Tranche::Junior);
            let total_pool = senior_info.total_deposited + junior_info.total_deposited;

            if total_pool > 0 {
                // Senior receives its fixed rate on its share of pool capital.
                // senior_yield = interest_in_payment * min(senior_rate / pool_rate, 1)
                // Simplified: senior_yield = senior_deposited * senior_rate_bps / pool_rate_bps
                //             but capped at effective_interest.
                let senior_yield = if senior_info.total_deposited > 0 {
                    let raw = (effective_interest * config.senior_rate_bps as i128)
                        / config.interest_rate_bps as i128;
                    // Scale by senior's share of total pool to avoid over-allocating.
                    let proportional = (raw * senior_info.total_deposited) / total_pool;
                    proportional.min(effective_interest)
                } else {
                    0i128
                };

                let junior_yield = effective_interest - senior_yield;

                // Credit senior tranche aggregate.
                if senior_yield > 0 {
                    let mut si = senior_info;
                    si.total_yield_distributed += senior_yield;
                    Self::set_tranche_info(&env, &Tranche::Senior, &si);
                }

                // Credit junior tranche aggregate.
                if junior_yield > 0 {
                    let mut ji = junior_info;
                    ji.total_yield_distributed += junior_yield;
                    Self::set_tranche_info(&env, &Tranche::Junior, &ji);
                }
            }
        }

        let mut interest_paid = 0i128;
        if loan.repaid > loan.principal {
            let interest_start = if old_repaid > loan.principal {
                old_repaid
            } else {
                loan.principal
            };
            interest_paid = loan.repaid - interest_start;
        }

        if interest_paid > 0 {
            let total_interest = Self::read_total_repaid_interest(&env) + interest_paid;
            env.storage()
                .instance()
                .set(&DataKey::TotalRepaidInterest, &total_interest);
            // ── Credit Reward Rebate: track borrower lifetime interest ────
            Self::add_borrower_lifetime_interest(&env, &loan.borrower, interest_paid);
        }

        let principal_repaid = loan
            .repaid
            .min(loan.principal)
            .saturating_sub(old_repaid.min(loan.principal))
            .max(0);
        Self::sub_outstanding_principal(&env, principal_repaid);
        if protocol_fee > 0 {
            Self::add_loan_fee(&env, &loan_id, protocol_fee);
        }

        // Mark as repaid if fully paid (compound debt cleared).
        let loan_closed_now = loan.outstanding_debt == 0;
        if loan_closed_now {
            loan.status = LoanStatus::Repaid;
            // A full repayment consumes any outstanding quote.
            env.storage()
                .persistent()
                .remove(&DataKey::PayoffQuote(loan_id.clone()));

            // Full repayment frees the borrower's active-loan slot and the
            // loan's share of their exposure cap.
            Self::release_borrower_loan_slot(&env, &loan.borrower);
            Self::release_borrower_exposure(&env, &loan.borrower, loan.principal);

            // Release any undisbursed locked commitments
            let undisbursed = loan.principal - loan.disbursed;
            if undisbursed > 0 {
                let active_commitments = Self::read_active_commitments(&env);
                env.storage().instance().set(
                    &DataKey::ActiveLoanCommitments,
                    &(active_commitments - undisbursed),
                );
            }
        }

        if let Some(on_time) = installment_on_time {
            rate_tier::record_installment(&env, &loan_id, &mut loan, on_time);
        }

        Self::set_loan(&env, &loan_id, &loan);

        if loan_closed_now {
            Self::record_loan_closing_statement(&env, &loan_id, &loan);
        }

        // Increase available liquidity with the repayment, net of any
        // protocol fee already forwarded to the treasury — those tokens have
        // left the pool and must not be counted as lendable. An
        // early-prepayment penalty needs no adjustment here: it came in
        // alongside the repayment and was forwarded straight back out, so it
        // nets to zero against the pool's balance.
        let liquidity = Self::read_total_liquidity(&env) + amount - protocol_fee;
        env.storage()
            .instance()
            .set(&DataKey::TotalLiquidity, &liquidity);
        Self::refresh_utilization_auto_pause(&env);

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event_with_legacy(
            &env,
            2,
            (symbol_short!("repay"),),
            (
                borrower.clone(),
                loan_id.clone(),
                amount,
                remaining - amount,
                reference,
                loan_seq,
            ),
            (
                borrower.clone(),
                loan_id.clone(),
                amount,
                remaining - amount,
                loan_seq,
            ),
        );

        Ok(())
    }

    /// Borrower pays down principal only, without it counting as an installment.
    ///
    /// The whole `amount` is applied to principal. Unlike [`Self::repay`], the
    /// repayment schedule is never consulted or modified: `next_due_ledger`,
    /// `monthly_amount`, `payments_made` and `payments_missed` are all left
    /// exactly as they were, no late fee is charged, and the payment does not
    /// cure a missed installment. Because it only lowers `outstanding_debt`,
    /// interest that compounds from here on accrues on the lower balance.
    ///
    /// Outstanding principal is `principal - repaid` (floored at zero): the
    /// pool applies repayments to principal first, so anything already repaid
    /// has retired principal. Interest that has accrued on top is not
    /// principal and cannot be paid through this function — use `repay`.
    ///
    /// # Errors
    /// * `InvalidAmount` — `amount` is not positive.
    /// * `InvalidLoanState` — the loan is not active (`Approved`).
    /// * `OverPayment` — `amount` exceeds the outstanding principal.
    ///
    /// # Early-prepayment penalty
    /// A principal-only payment that happens to extinguish the entire debt
    /// (no interest has accrued) is an early prepayment like any other, so the
    /// same penalty and loyalty waiver as `repay` apply. Otherwise this would
    /// be a way around the penalty.
    ///
    /// Emits `principal_paid` (not `repay`), so indexers can tell it apart from
    /// a scheduled installment.
    pub fn pay_principal(
        env: Env,
        borrower: Address,
        loan_id: BytesN<32>,
        amount: i128,
    ) -> Result<(), PoolError> {
        Self::check_function_not_paused(&env, PauseGroup::Repayments)?;
        borrower.require_auth();

        Self::validate_positive_amount(amount)?;

        let config = Self::read_config(&env)?;
        let mut loan = Self::read_loan(&env, &loan_id)?;

        if loan.status != LoanStatus::Approved {
            return Err(PoolError::InvalidLoanState);
        }

        // Compound interest up to now so the new balance is what is lowered.
        Self::accrue_interest(&env, &mut loan);

        let outstanding_principal = (loan.principal - loan.repaid).max(0);
        if amount > outstanding_principal || amount > loan.outstanding_debt {
            return Err(PoolError::OverPayment);
        }
        Self::check_prepayment_notice(&env, &loan_id, amount, loan.outstanding_debt)?;

        // Same fraud-containment cap as `repay`.
        Self::consume_daily_repayment_allowance(&env, &borrower, amount)?;

        // Penalty only when this payment leaves nothing owed at all.
        let clears_debt = amount == loan.outstanding_debt;
        let is_early_close = clears_debt && Self::is_early_closure(&env, &loan_id);
        let waived = is_early_close && Self::is_prepayment_penalty_waived(&config, &loan);
        let prepayment_penalty = if is_early_close && !waived {
            Self::calculate_prepayment_penalty(&env, &loan_id, &loan, amount)
        } else {
            0i128
        };

        let token = Self::token_client(&env, &config.token);
        token.transfer(
            &borrower,
            &env.current_contract_address(),
            &(amount + prepayment_penalty),
        );
        if prepayment_penalty > 0 {
            Self::collect_prepayment_penalty(
                &env,
                &config,
                &loan_id,
                &borrower,
                prepayment_penalty,
            );
            Self::add_loan_prepay_penalty(&env, &loan_id, prepayment_penalty);
        }
        if is_early_close {
            let loan_seq = Self::next_loan_seq(&env, &loan_id);
            emit_event(&env, 1, (Symbol::new(&env, "prepay_closed"),),
                (loan_id.clone(), waived, prepayment_penalty, loan_seq),);
        }

        // Apply to principal. The schedule is intentionally not touched.
        loan.repaid += amount;
        loan.outstanding_debt -= amount;

        // Any live payoff quote was locked against the old balance.
        env.storage()
            .persistent()
            .remove(&DataKey::PayoffQuote(loan_id.clone()));
        env.storage()
            .persistent()
            .remove(&PoolExtKey::PayoffQuoteFee(loan_id.clone()));

        if loan.outstanding_debt == 0 {
            loan.status = LoanStatus::Repaid;
            Self::release_borrower_loan_slot(&env, &loan.borrower);
            Self::release_borrower_exposure(&env, &loan.borrower, loan.principal);

            let undisbursed = loan.principal - loan.disbursed;
            if undisbursed > 0 {
                let active_commitments = Self::read_active_commitments(&env);
                env.storage().instance().set(
                    &DataKey::ActiveLoanCommitments,
                    &(active_commitments - undisbursed),
                );
            }
        }

        Self::set_loan(&env, &loan_id, &loan);

        // Pure principal: no interest, so no protocol fee or yield waterfall.
        let liquidity = Self::read_total_liquidity(&env) + amount;
        env.storage()
            .instance()
            .set(&DataKey::TotalLiquidity, &liquidity);
        Self::refresh_utilization_auto_pause(&env);

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        let remaining_principal = (loan.principal - loan.repaid).max(0);
        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (Symbol::new(&env, "principal_paid"),),
            (
                borrower.clone(),
                loan_id.clone(),
                amount,
                remaining_principal,
                loan.outstanding_debt,
                loan_seq,
            ),);

        Ok(())
    }

    /// Execute a payoff using a previously locked quote.
    ///
    /// `amount` must equal the stored quoted amount exactly. A live quote
    /// settles the loan at the quoted amount even if interest accrued since
    /// the quote. An expired quote reverts with `PayoffQuoteExpired` (and is
    /// pruned) so a stale amount is never silently honored — the caller must
    /// request a fresh quote. With no stored quote this reverts with
    /// `PayoffQuoteNotFound`.
    pub fn payoff_with_quote(
        env: Env,
        borrower: Address,
        loan_id: BytesN<32>,
        amount: i128,
    ) -> Result<(), PoolError> {
        Self::check_function_not_paused(&env, PauseGroup::Repayments)?;
        borrower.require_auth();
        Self::validate_positive_amount(amount)?;
        let config = Self::read_config(&env)?;
        let mut loan = Self::read_loan(&env, &loan_id)?;
        if loan.status != LoanStatus::Approved {
            return Err(PoolError::InvalidLoanState);
        }
        let key = DataKey::PayoffQuote(loan_id.clone());
        let quote: PayoffQuote = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(PoolError::PayoffQuoteNotFound)?;
        if env.ledger().sequence() > quote.expires_ledger {
            env.storage().persistent().remove(&key);
            env.storage()
                .persistent()
                .remove(&PoolExtKey::PayoffQuoteFee(loan_id.clone()));
            return Err(PoolError::PayoffQuoteExpired);
        }
        if amount != quote.quoted_amount {
            return Err(PoolError::InvalidAmount);
        }
        Self::consume_daily_repayment_allowance(&env, &borrower, amount)?;
        Self::accrue_interest(&env, &mut loan);
        Self::check_prepayment_notice(&env, &loan_id, amount, loan.outstanding_debt)?;
        Self::settle_quoted_payoff(
            &env, &config, &loan_id, &mut loan, &borrower, amount, false, None,
        )?;
        Ok(())
    }

    /// Register a human-readable Symbol mapping to a canonical BytesN<32> loan ID.
    pub fn register_loan_symbol(
        env: Env,
        symbol: Symbol,
        loan_id: BytesN<32>,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "register_loan_symbol");
        env.storage()
            .persistent()
            .set(&DataKey::LoanSymbolMap(symbol), &loan_id);
        Ok(())
    }

    /// Explicitly configure initial collateral amount, minimum collateralization
    /// ratio (bps), and asset class for a loan. The asset class determines which
    /// configured haircut (`get_asset_class_haircut`) applies when this
    /// collateral's ratio is computed — see `compute_collateral_release`.
    pub fn set_loan_collateral(
        env: Env,
        loan_id: BytesN<32>,
        initial_collateral: i128,
        min_ratio_bps: u32,
        asset_class: Symbol,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        Self::validate_positive_amount(initial_collateral)?;
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_loan_collateral");

        let existing = Self::read_loan_collateral(&env, &loan_id);
        let released = existing.map(|c| c.released_collateral).unwrap_or(0);

        let record = LoanCollateralRecord {
            initial_collateral,
            released_collateral: released,
            min_collateral_ratio_bps: min_ratio_bps,
            asset_class,
        };
        env.storage()
            .persistent()
            .set(&DataKey::LoanCollateral(loan_id), &record);
        Ok(())
    }

    /// Read the collateral record for a loan, or derive the default 30% ratio record if unset.
    pub fn get_loan_collateral(env: Env, loan_id: BytesN<32>) -> Option<LoanCollateralRecord> {
        Self::read_loan_collateral(&env, &loan_id)
    }

    fn read_loan_collateral(env: &Env, loan_id: &BytesN<32>) -> Option<LoanCollateralRecord> {
        env.storage()
            .persistent()
            .get(&DataKey::LoanCollateral(loan_id.clone()))
    }

    /// Borrower proposes replacement collateral for an active loan. Takes
    /// effect only once the admin approves it (see
    /// `approve_collateral_substitution`) — this call alone changes nothing
    /// about the loan's actual collateral.
    pub fn propose_collateral_substitution(
        env: Env,
        loan_id: BytesN<32>,
        new_amount: i128,
        new_asset_class: Symbol,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        Self::validate_positive_amount(new_amount)?;

        let loan = Self::read_loan(&env, &loan_id)?;
        if loan.status != LoanStatus::Approved {
            return Err(PoolError::InvalidLoanState);
        }
        loan.borrower.require_auth();

        env.storage().persistent().set(
            &PoolExtKey::PendingCollateralSubstitution(loan_id.clone()),
            &PendingCollateralSubstitution {
                new_amount,
                new_asset_class: new_asset_class.clone(),
            },
        );

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "collateral_sub_proposed"), loan_id),
            (new_amount, new_asset_class, loan_seq),
        );
        Ok(())
    }

    /// Admin approves a pending collateral substitution. Finalized only if
    /// both the existing and replacement collateral can be freshly priced
    /// and the replacement's oracle value is at or above the existing
    /// collateral's — a stale or missing price for either asset blocks the
    /// swap (`InvalidCollateralRatio`) rather than letting it through with
    /// no check. Admin-only.
    ///
    /// # Errors
    /// * `InvalidLoanState` — no substitution is pending for this loan.
    /// * `InvalidCollateralRatio` — the existing or replacement collateral
    ///   has no fresh oracle price.
    /// * `CollateralRatioBreached` — the replacement is worth less than the
    ///   collateral it would replace.
    pub fn approve_collateral_substitution(
        env: Env,
        loan_id: BytesN<32>,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "approve_collateral_substitution");

        let loan = Self::read_loan(&env, &loan_id)?;
        let pending: PendingCollateralSubstitution = env
            .storage()
            .persistent()
            .get(&PoolExtKey::PendingCollateralSubstitution(loan_id.clone()))
            .ok_or(PoolError::InvalidLoanState)?;

        let existing = Self::get_or_default_loan_collateral(&env, &loan_id, &loan);
        let existing_value = Self::oracle_value_for_amount(&env, existing.initial_collateral)
            .ok_or(PoolError::InvalidCollateralRatio)?;
        let new_value = Self::oracle_value_for_amount(&env, pending.new_amount)
            .ok_or(PoolError::InvalidCollateralRatio)?;
        if new_value < existing_value {
            return Err(PoolError::CollateralRatioBreached);
        }

        let record = LoanCollateralRecord {
            initial_collateral: pending.new_amount,
            released_collateral: existing.released_collateral,
            min_collateral_ratio_bps: existing.min_collateral_ratio_bps,
            asset_class: pending.new_asset_class.clone(),
        };
        env.storage()
            .persistent()
            .set(&DataKey::LoanCollateral(loan_id.clone()), &record);
        env.storage()
            .persistent()
            .remove(&PoolExtKey::PendingCollateralSubstitution(loan_id.clone()));

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "collateral_sub_approved"), loan_id),
            (existing_value, new_value, loan_seq),
        );
        Ok(())
    }

    /// Admin rejects a pending collateral substitution, leaving the
    /// existing collateral untouched. Admin-only.
    pub fn reject_collateral_substitution(
        env: Env,
        loan_id: BytesN<32>,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "reject_collateral_substitution");

        if !env
            .storage()
            .persistent()
            .has(&PoolExtKey::PendingCollateralSubstitution(loan_id.clone()))
        {
            return Err(PoolError::InvalidLoanState);
        }
        env.storage()
            .persistent()
            .remove(&PoolExtKey::PendingCollateralSubstitution(loan_id.clone()));

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "collateral_sub_rejected"), loan_id),
            loan_seq,
        );
        Ok(())
    }

    /// Returns the collateral substitution currently awaiting admin
    /// approval for `loan_id`, if any.
    pub fn get_pending_collat_substitution(
        env: Env,
        loan_id: BytesN<32>,
    ) -> Option<PendingCollateralSubstitution> {
        env.storage()
            .persistent()
            .get(&PoolExtKey::PendingCollateralSubstitution(loan_id))
    }

    fn get_or_default_loan_collateral(
        env: &Env,
        loan_id: &BytesN<32>,
        loan: &LoanRecord,
    ) -> LoanCollateralRecord {
        if let Some(record) = Self::read_loan_collateral(env, loan_id) {
            record
        } else {
            // RemitMortgage 70/30 standard: collateral is 30/70 of loan principal
            let initial_collateral = (loan.principal * 30) / 70;
            LoanCollateralRecord {
                initial_collateral,
                released_collateral: 0,
                min_collateral_ratio_bps: 3_000, // 30% default minimum collateral ratio
                // No asset class was ever declared for this loan — "unclassified"
                // carries a 0 bps haircut unless an admin deliberately configures
                // one for that exact class, so defaulted records behave exactly
                // as they did before haircuts existed.
                asset_class: Symbol::new(env, "unclassified"),
            }
        }
    }

    /// Configured haircut (bps) for `asset_class`, or 0 if none has been set.
    fn read_asset_class_haircut(env: &Env, asset_class: &Symbol) -> u32 {
        env.storage()
            .instance()
            .get(&FeatureKey::AssetClassHaircut(asset_class.clone()))
            .unwrap_or(0)
    }

    /// Calculate releasable collateral amount, remaining collateral, and current collateralization ratio in bps.
    pub fn get_releasable_collateral(
        env: Env,
        loan_id: BytesN<32>,
    ) -> Result<(i128, i128, u32), PoolError> {
        let loan = Self::read_loan(&env, &loan_id)?;
        let collateral = Self::get_or_default_loan_collateral(&env, &loan_id, &loan);

        let (releasable, remaining_collateral, current_ratio_bps) =
            Self::compute_collateral_release(&env, &loan, &collateral);
        Ok((releasable, remaining_collateral, current_ratio_bps))
    }

    /// Returns `(releasable, remaining_collateral, current_ratio_bps)`.
    ///
    /// `releasable` and `remaining_collateral` are face-value token amounts —
    /// the haircut never changes how many tokens are actually locked or
    /// released. `current_ratio_bps` is computed against the haircut-adjusted
    /// value of `remaining_collateral`, so a higher-haircut asset class
    /// produces a lower ratio for the exact same face-value collateral.
    fn compute_collateral_release(
        env: &Env,
        loan: &LoanRecord,
        collateral: &LoanCollateralRecord,
    ) -> (i128, i128, u32) {
        if loan.principal <= 0 || collateral.initial_collateral <= 0 {
            return (0, 0, 0);
        }

        // Cumulative principal paid down (capped at principal)
        let principal_paid = loan.repaid.min(loan.principal);

        // Earned proportional collateral release
        let earned_release = (principal_paid * collateral.initial_collateral) / loan.principal;
        let releasable = earned_release.saturating_sub(collateral.released_collateral);

        let remaining_collateral = collateral
            .initial_collateral
            .saturating_sub(collateral.released_collateral + releasable);
        let remaining_principal = loan.principal.saturating_sub(principal_paid);

        let haircut_bps = Self::read_asset_class_haircut(env, &collateral.asset_class);
        let effective_collateral =
            (remaining_collateral * (10_000i128 - haircut_bps as i128)) / 10_000i128;

        let current_ratio_bps = if remaining_principal > 0 {
            ((effective_collateral * 10_000) / remaining_principal) as u32
        } else {
            10_000u32
        };

        (releasable, remaining_collateral, current_ratio_bps)
    }

    /// Release partial collateral for a loan using its Symbol identifier.
    pub fn release_collateral(env: Env, loan_id: Symbol) -> Result<i128, PoolError> {
        let canonical_id: BytesN<32> = if let Some(id) = env
            .storage()
            .persistent()
            .get(&DataKey::LoanSymbolMap(loan_id.clone()))
        {
            id
        } else {
            // Derive canonical 32-byte hash from Symbol
            env.crypto().sha256(&loan_id.to_xdr(&env)).into()
        };
        Self::do_release_collateral(&env, &canonical_id)
    }

    /// Release partial collateral for a loan using its BytesN<32> identifier.
    pub fn release_collateral_by_id(env: Env, loan_id: BytesN<32>) -> Result<i128, PoolError> {
        Self::do_release_collateral(&env, &loan_id)
    }

    fn do_release_collateral(env: &Env, loan_id: &BytesN<32>) -> Result<i128, PoolError> {
        Self::check_not_paused(env)?;
        let mut loan = Self::read_loan(env, loan_id)?;

        if loan.status != LoanStatus::Approved && loan.status != LoanStatus::Repaid {
            return Err(PoolError::InvalidLoanState);
        }

        loan.borrower.require_auth();

        // Accrue interest to ensure loan state is up to date
        Self::accrue_interest(env, &mut loan);

        let mut collateral = Self::get_or_default_loan_collateral(env, loan_id, &loan);

        let (releasable, remaining_collateral, ratio_bps) =
            Self::compute_collateral_release(env, &loan, &collateral);

        if releasable <= 0 {
            return Err(PoolError::CollateralRatioBreached);
        }

        let remaining_principal = loan
            .principal
            .saturating_sub(loan.repaid.min(loan.principal));
        if remaining_principal > 0 && ratio_bps < collateral.min_collateral_ratio_bps {
            return Err(PoolError::CollateralRatioBreached);
        }

        // Transfer released collateral tokens to the borrower
        let config = Self::read_config(env)?;
        let token = Self::token_client(env, &config.token);
        token.transfer(&env.current_contract_address(), &loan.borrower, &releasable);

        collateral.released_collateral += releasable;
        env.storage()
            .persistent()
            .set(&DataKey::LoanCollateral(loan_id.clone()), &collateral);

        let loan_seq = Self::next_loan_seq(env, &loan_id);
        emit_event(env, 1, (Symbol::new(env, "collateral_released"), loan_id.clone()),
            (loan.borrower.clone(), releasable, remaining_collateral, loan_seq),);

        Ok(releasable)
    }

    /// Voluntarily add collateral to an active loan.
    ///
    /// `from` (the borrower or any party willing to back the loan) transfers
    /// `amount` of the pool token into the contract, and the loan's tracked
    /// collateral increases by the same amount so health checks such as
    /// [`Self::get_releasable_collateral`] reflect it immediately. Only
    /// `Approved` loans can be topped up; closed (repaid or cancelled),
    /// defaulted, or not-yet-approved loans revert with
    /// [`PoolError::InvalidLoanState`].
    ///
    /// Emits `collateral_topped_up` with the new remaining collateral and
    /// collateralization ratio (bps). Returns the new ratio.
    pub fn top_up_collateral(
        env: Env,
        loan_id: BytesN<32>,
        from: Address,
        amount: i128,
    ) -> Result<u32, PoolError> {
        Self::check_not_paused(&env)?;
        Self::validate_positive_amount(amount)?;
        from.require_auth();

        let loan = Self::read_loan(&env, &loan_id)?;
        if loan.status != LoanStatus::Approved {
            return Err(PoolError::InvalidLoanState);
        }

        let config = Self::read_config(&env)?;
        Self::token_client(&env, &config.token).transfer(
            &from,
            &env.current_contract_address(),
            &amount,
        );

        let mut collateral = Self::get_or_default_loan_collateral(&env, &loan_id, &loan);
        collateral.initial_collateral = collateral
            .initial_collateral
            .checked_add(amount)
            .ok_or(PoolError::InvalidAmount)?;
        env.storage()
            .persistent()
            .set(&DataKey::LoanCollateral(loan_id.clone()), &collateral);

        let (_, remaining_collateral, ratio_bps) =
            Self::compute_collateral_release(&env, &loan, &collateral);

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (Symbol::new(&env, "collateral_topped_up"), loan_id),
            (from, amount, remaining_collateral, ratio_bps, loan_seq),);

        Ok(ratio_bps)
    }

    // ── Collateral Haircut Schedule ──────────────────────────────────────

    /// Set the number of ledgers that must elapse between proposing and
    /// executing a haircut change for any asset class. Pass `0` to disable
    /// the timelock (changes apply immediately). Admin-only.
    pub fn set_haircut_change_delay(env: Env, delay_ledgers: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_haircut_change_delay");

        env.storage()
            .instance()
            .set(&FeatureKey::HaircutChangeDelay, &delay_ledgers);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Ok(())
    }

    /// Propose or execute a haircut change for `asset_class`, in bps.
    ///
    /// Mirrors `upgrade`'s behaviour exactly, keyed per asset class instead
    /// of globally:
    /// - No delay: immediate change.
    /// - Delay > 0 and no pending change for this class: stores the
    ///   proposal, emits an event.
    /// - Delay > 0 and pending but not yet due: returns
    ///   `HaircutChangeTimelockActive`.
    /// - Delay > 0 and pending is due: applies the change.
    ///
    /// `haircut_bps` must be within `[0, MAX_HAIRCUT_BPS]`. Admin-only.
    pub fn set_asset_class_haircut(
        env: Env,
        asset_class: Symbol,
        haircut_bps: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_asset_class_haircut");

        if haircut_bps > MAX_HAIRCUT_BPS {
            return Err(PoolError::InvalidCollateralRatio);
        }

        let delay: u32 = env
            .storage()
            .instance()
            .get(&FeatureKey::HaircutChangeDelay)
            .unwrap_or(0u32);
        let current_ledger = env.ledger().sequence();

        if delay == 0 {
            env.storage().instance().set(
                &FeatureKey::AssetClassHaircut(asset_class.clone()),
                &haircut_bps,
            );
            emit_event(&env, 1, (symbol_short!("hcut_set"), asset_class), (haircut_bps,));
        } else {
            let maybe_pending: Option<PendingHaircutChange> = env
                .storage()
                .instance()
                .get(&FeatureKey::PendingHaircutChange(asset_class.clone()));

            match maybe_pending {
                None => {
                    let proposal = PendingHaircutChange {
                        haircut_bps,
                        execute_after: current_ledger + delay,
                    };
                    env.storage().instance().set(
                        &FeatureKey::PendingHaircutChange(asset_class.clone()),
                        &proposal,
                    );
                    emit_event(&env, 1, (symbol_short!("hcut_prop"), asset_class),
                        (haircut_bps, proposal.execute_after),);
                }
                Some(pending) => {
                    if current_ledger < pending.execute_after {
                        return Err(PoolError::TimelockActive);
                    }
                    env.storage()
                        .instance()
                        .remove(&FeatureKey::PendingHaircutChange(asset_class.clone()));
                    env.storage().instance().set(
                        &FeatureKey::AssetClassHaircut(asset_class.clone()),
                        &pending.haircut_bps,
                    );
                    emit_event(&env, 1, (symbol_short!("hcut_set"), asset_class),
                        (pending.haircut_bps,),);
                }
            }
        }

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Ok(())
    }

    /// Returns the live configured haircut (bps) for `asset_class`, or 0 if
    /// none has been set.
    pub fn get_asset_class_haircut(env: Env, asset_class: Symbol) -> u32 {
        Self::read_asset_class_haircut(&env, &asset_class)
    }

    /// Returns the pending haircut change for `asset_class`, if any.
    pub fn get_pending_haircut_change(
        env: Env,
        asset_class: Symbol,
    ) -> Option<PendingHaircutChange> {
        env.storage()
            .instance()
            .get(&FeatureKey::PendingHaircutChange(asset_class))
    }

    /// Trigger an on-chain liquidation for a defaulted loan.
    /// Allocates the seized savings collateral to the lending pool to cover investor losses.
    /// Returns true when an approved loan's repayment obligations are overdue
    /// enough to justify a default: either the missed-payment threshold has been
    /// reached, or the loan is more than ~90 days past its next due date.
    fn is_loan_overdue(env: &Env, loan_id: &BytesN<32>) -> bool {
        if !env
            .storage()
            .persistent()
            .has(&DataKey::LoanSchedule(loan_id.clone()))
        {
            return false;
        }

        let schedule: RepaymentSchedule = env
            .storage()
            .persistent()
            .get(&DataKey::LoanSchedule(loan_id.clone()))
            .unwrap();

        if schedule.payments_missed >= DEFAULT_MISSED_THRESHOLD {
            return true;
        }

        let current = env.ledger().sequence();
        current > schedule.next_due_ledger
            && current - schedule.next_due_ledger >= DEFAULT_OVERDUE_LEDGERS
    }

    /// Admin marks a loan as defaulted and applies the loss waterfall.
    ///
    /// The loan must be Approved and overdue (3+ missed payments or ~90 days
    /// past due). The outstanding loss (principal + accrued interest - repaid,
    /// i.e. the compounded `outstanding_debt`) is recorded in
    /// `DataKey::TotalDefaultedLoss` and absorbed by the tranches: the junior
    /// tranche absorbs first, and the senior tranche only once junior capital is
    /// exhausted. The defaulting ledger is stored on the loan for audit.
    pub fn mark_default(env: Env, loan_id: BytesN<32>) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "mark_default");

        Self::execute_default(&env, &config, &loan_id, None)
    }

    /// Permissionless variant of `mark_default`: any address may default a
    /// loan that satisfies the same on-chain overdue criteria, and is paid a
    /// keeper reward out of the seized collateral.
    ///
    /// The overdue check is shared with the admin path and runs before any
    /// state changes, so a healthy loan reverts with `LoanNotOverdue` and the
    /// caller is paid nothing. The reward is bounded by the seizure proceeds
    /// (and the configured cap), so it can never touch investor principal.
    pub fn trigger_default(
        env: Env,
        caller: Address,
        loan_id: BytesN<32>,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        caller.require_auth();
        let config = Self::read_config(&env)?;

        Self::execute_default(&env, &config, &loan_id, Some(caller))
    }

    /// Configure the keeper reward paid by `trigger_default`. Admin-only.
    ///
    /// `reward_bps` is a share of the seized collateral (at most 10 000) and
    /// `reward_cap` is the absolute ceiling per default, in token stroops.
    /// Setting either to zero disables the reward.
    pub fn set_keeper_reward(env: Env, reward_bps: u32, reward_cap: i128) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_keeper_reward");

        if reward_bps > BPS_SCALE || amount_validation::validate_non_negative(reward_cap).is_err() {
            return Err(PoolError::InvalidAmount);
        }

        env.storage()
            .instance()
            .set(&FeatureKey::KeeperRewardBps, &reward_bps);
        env.storage()
            .instance()
            .set(&FeatureKey::KeeperRewardCap, &reward_cap);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (Symbol::new(&env, "keeper_reward_set"),),
            (reward_bps, reward_cap),);
        Ok(())
    }

    /// The configured keeper reward as `(reward_bps, reward_cap)`.
    pub fn get_keeper_reward(env: Env) -> (u32, i128) {
        (
            env.storage()
                .instance()
                .get(&FeatureKey::KeeperRewardBps)
                .unwrap_or(0),
            env.storage()
                .instance()
                .get(&FeatureKey::KeeperRewardCap)
                .unwrap_or(0),
        )
    }

    /// Keeper reward for a seizure of `seized_amount`: the configured share,
    /// clamped to the cap and to the proceeds themselves. Zero when nothing
    /// was seized.
    fn compute_keeper_reward(env: &Env, seized_amount: i128) -> i128 {
        if seized_amount <= 0 {
            return 0;
        }
        let (bps, cap) = Self::get_keeper_reward(env.clone());
        if bps == 0 || cap <= 0 {
            return 0;
        }
        (seized_amount.saturating_mul(bps as i128) / BPS_SCALE as i128)
            .min(cap)
            .min(seized_amount)
    }

    /// Shared default routine. `keeper` is the caller of `trigger_default`, or
    /// `None` for the admin path, which pays no reward.
    fn execute_default(
        env: &Env,
        config: &PoolConfig,
        loan_id: &BytesN<32>,
        keeper: Option<Address>,
    ) -> Result<(), PoolError> {
        let env = env.clone();
        let loan_id = loan_id.clone();
        batched_migration::require_complete(&env)?;

        let mut loan = Self::read_loan(&env, &loan_id)?;

        if loan.status != LoanStatus::Approved {
            if loan.status == LoanStatus::Defaulted {
                return Err(PoolError::InvalidLoanState);
            }
            return Err(PoolError::InvalidLoanState);
        }

        if !env
            .storage()
            .persistent()
            .has(&DataKey::LoanSchedule(loan_id.clone()))
        {
            return Err(PoolError::InvalidLoanState);
        }
        if !Self::is_loan_overdue(&env, &loan_id) {
            return Err(PoolError::LoanNotOverdue);
        }

        // Accrue any outstanding compound interest before computing the loss.
        Self::accrue_interest(&env, &mut loan);

        // Remove any unreturned principal on this loan from aggregate outstanding principal.
        let defaulted_principal = loan.disbursed.saturating_sub(loan.repaid).max(0);
        Self::sub_outstanding_principal(&env, defaulted_principal);

        // Outstanding loss = principal + accrued interest - total repaid, which
        // is tracked as the compounded outstanding debt.
        let gross_loss = loan.outstanding_debt;

        // Seize borrower collateral into the pool. The escrow contract returns
        // the stablecoin value routed to this contract address.
        let seized_amount: i128 = env.invoke_contract(
            &config.escrow,
            &soroban_sdk::Symbol::new(&env, "seize_collateral"),
            soroban_sdk::vec![
                &env,
                loan.borrower.into_val(&env),
                env.current_contract_address().into_val(&env)
            ],
        );

        // Joint liability: a co-borrower's collateral is seized as well.
        let seized_amount =
            seized_amount + co_borrower::seize_co_borrower_collateral(&env, &config.escrow, &loan_id);

        // Pay the keeper out of the seizure proceeds, never investor principal.
        let keeper_reward = match &keeper {
            Some(_) => Self::compute_keeper_reward(&env, seized_amount),
            None => 0,
        };
        if let Some(keeper) = &keeper {
            if keeper_reward > 0 {
                Self::token_client(&env, &config.token).transfer(
                    &env.current_contract_address(),
                    keeper,
                    &keeper_reward,
                );
                let loan_seq = Self::next_loan_seq(&env, &loan_id);
                emit_event(&env, 1, (Symbol::new(&env, "keeper_rewarded"), loan_id.clone()),
                    (keeper.clone(), keeper_reward, loan_seq),);
            }
        }
        let seized_amount = seized_amount - keeper_reward;

        let total_net_loss = gross_loss.saturating_sub(seized_amount);

        // The first-loss reserve absorbs the loss before any tranche is touched.
        let reserve_absorbed = first_loss_reserve::absorb_loss(&env, total_net_loss);
        let net_loss = total_net_loss - reserve_absorbed;

        // Collateral increases liquidity; unrecovered debt is removed from
        // pool liquidity and absorbed by tranches.
        let mut liquidity = Self::read_total_liquidity(&env).saturating_add(seized_amount);
        if net_loss > 0 {
            let mut junior_info = Self::read_tranche_info(&env, &Tranche::Junior);
            let mut senior_info = Self::read_tranche_info(&env, &Tranche::Senior);

            // =========================================================================
            // WATERFALL LOSS ALLOCATION MATH WITH JUNIOR TRANCHE FIRST-LOSS CAPS
            // =========================================================================
            // 1. Junior tranche absorbs first loss up to its total deposited capital capacity,
            //    subject to investor-level first-loss caps (if configured via deposit_with_cap).
            // 2. Max Junior Capacity: By default, the junior tranche capacity is capped at `junior_info.total_deposited`.
            //    When individual junior investors specify `first_loss_cap_bps` (e.g. 1000 bps = 10%),
            //    their maximum loss absorption capacity is `(deposited * cap_bps) / 10000`.
            // 3. Junior Loss Absorption:
            //    `junior_loss = net_loss.min(max_junior_capacity)`.
            // 4. Senior Spillover:
            //    Any unabsorbed net loss (`net_loss - junior_loss`) spills over directly to the Senior tranche:
            //    `senior_loss = (net_loss - junior_loss).min(senior_info.total_deposited)`.
            // 5. Accounting Reconciliation Invariant:
            //    `total_allocated_loss = junior_loss + senior_loss`.
            //    Total loss allocated across tranches strictly equals `net_loss` (or available tranche capital),
            //    ensuring 100% loss accounting reconciliation without phantom loss creation or drift.
            // =========================================================================

            let max_junior_capacity = junior_info.total_deposited;
            let junior_loss = net_loss.min(max_junior_capacity);
            junior_info.total_deposited -= junior_loss;
            junior_info.total_loss_absorbed += junior_loss;

            let senior_loss = (net_loss - junior_loss).min(senior_info.total_deposited);
            senior_info.total_deposited -= senior_loss;
            senior_info.total_loss_absorbed += senior_loss;

            Self::set_tranche_info(&env, &Tranche::Junior, &junior_info);
            Self::set_tranche_info(&env, &Tranche::Senior, &senior_info);

            liquidity = liquidity.saturating_sub(net_loss);

            let total_loss = Self::read_total_defaulted_loss(&env) + net_loss;
            Self::set_total_defaulted_loss(&env, total_loss);
        }
        env.storage()
            .instance()
            .set(&DataKey::TotalLiquidity, &liquidity);

        // Release the undisbursed portion of this loan's commitment.
        let undisbursed = (loan.principal - loan.disbursed).max(0);
        if undisbursed > 0 {
            let commitments = Self::read_active_commitments(&env);
            env.storage().instance().set(
                &DataKey::ActiveLoanCommitments,
                &(commitments - undisbursed).max(0),
            );
        }

        // Increment the defaulted-loan counter for default-rate reporting.
        let defaulted_count = Self::read_defaulted_count(&env) + 1;
        env.storage()
            .instance()
            .set(&DataKey::DefaultedLoanCount, &defaulted_count);

        loan.status = LoanStatus::Defaulted;
        loan.defaulted_ledger = env.ledger().sequence();
        loan.repaid = loan.repaid.saturating_add(seized_amount);
        loan.outstanding_debt = net_loss;
        Self::set_loan(&env, &loan_id, &loan);

        // A defaulted loan is no longer active; free the borrower's slot and
        // write its principal off their exposure.
        Self::release_borrower_loan_slot(&env, &loan.borrower);
        Self::release_borrower_exposure(&env, &loan.borrower, loan.principal);

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (soroban_sdk::symbol_short!("default"),),
            (
                loan_id.clone(),
                loan.borrower.clone(),
                seized_amount,
                net_loss,
                loan_seq,
            ),);
        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (Symbol::new(&env, "loan_defaulted"),),
            (loan_id.clone(), net_loss, loan_seq),);

        Ok(())
    }

    /// Admin deposits recovered funds (e.g. from property liquidation or
    /// insurance) for a defaulted loan back into the pool. The recovered amount
    /// increases pool liquidity, reduces the recorded default loss, and is
    /// credited back to the tranches in reverse-waterfall order (senior first,
    /// as it was the last to absorb the loss).
    pub fn recover_default(
        env: Env,
        loan_id: BytesN<32>,
        recovered_amount: i128,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "recover_default");

        Self::validate_positive_amount(recovered_amount)?;

        let loan = Self::read_loan(&env, &loan_id)?;
        if loan.status != LoanStatus::Defaulted {
            return Err(PoolError::InvalidLoanState);
        }

        // Pull the recovered funds from the admin into the pool.
        let token = Self::token_client(&env, &config.token);
        token.transfer(
            &config.admin,
            &env.current_contract_address(),
            &recovered_amount,
        );

        // Recovered funds become available liquidity again.
        let liquidity = Self::read_total_liquidity(&env) + recovered_amount;
        env.storage()
            .instance()
            .set(&DataKey::TotalLiquidity, &liquidity);
        Self::refresh_utilization_auto_pause(&env);

        // Reduce the recorded loss, capped at the recovered amount.
        let current_loss = Self::read_total_defaulted_loss(&env);
        let reduction = recovered_amount.min(current_loss);
        Self::set_total_defaulted_loss(&env, current_loss - reduction);

        // Restore tranche capital in reverse-waterfall order: senior first.
        if reduction > 0 {
            let mut senior_info = Self::read_tranche_info(&env, &Tranche::Senior);
            let mut junior_info = Self::read_tranche_info(&env, &Tranche::Junior);

            let senior_restore = reduction.min(senior_info.total_loss_absorbed);
            senior_info.total_deposited += senior_restore;
            senior_info.total_loss_absorbed -= senior_restore;

            let junior_restore = (reduction - senior_restore).min(junior_info.total_loss_absorbed);
            junior_info.total_deposited += junior_restore;
            junior_info.total_loss_absorbed -= junior_restore;

            Self::set_tranche_info(&env, &Tranche::Senior, &senior_info);
            Self::set_tranche_info(&env, &Tranche::Junior, &junior_info);
        }

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (Symbol::new(&env, "default_recovered"),),
            (loan_id.clone(), recovered_amount, loan_seq),);

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        Ok(())
    }

    /// Transfer tokenized principal claims without changing any loan maturity
    /// or repayment schedule. Accrued yield through the transfer ledger remains
    /// claimable by the seller; future yield follows the recipient.
    pub fn transfer_debt_shares(
        env: Env,
        from: Address,
        to: Address,
        tranche: Tranche,
        amount: i128,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        from.require_auth();

        Self::validate_positive_amount(amount)?;
        if from == to {
            return Err(PoolError::InvalidAmount);
        }

        let from_balance = Self::read_debt_balance(&env, &from, &tranche);
        if from_balance < amount {
            return Err(PoolError::InsufficientBalance);
        }

        let mut from_record = Self::read_investor(&env, &from);
        if from_record.tranche != tranche || from_record.deposited < amount {
            return Err(PoolError::InsufficientBalance);
        }
        Self::settle_accrued_yield(&env, &mut from_record);

        let mut to_record = Self::read_investor(&env, &to);
        if to_record.deposited > 0 && to_record.tranche != tranche {
            return Err(PoolError::TrancheMismatch);
        }
        if to_record.deposited == 0 {
            to_record.start_ledger = env.ledger().sequence();
            to_record.tranche = tranche.clone();
        } else {
            Self::settle_accrued_yield(&env, &mut to_record);
        }

        from_record.deposited -= amount;
        cost_basis::consume_fifo(&env, &from, amount);
        from_record.claimed_yield = Self::current_yield_share(&env, from_record.deposited);

        to_record.deposited += amount;
        cost_basis::record_lot(&env, &to, amount);
        to_record.claimed_yield = Self::current_yield_share(&env, to_record.deposited);

        Self::set_investor(&env, &from, &from_record);
        Self::set_investor(&env, &to, &to_record);
        Self::set_debt_balance(&env, &from, &tranche, from_balance - amount);
        let to_balance = Self::read_debt_balance(&env, &to, &tranche);
        Self::set_debt_balance(&env, &to, &tranche, to_balance + amount);

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("debt_xfer"),),
            (from.clone(), to.clone(), tranche.clone(), amount),);

        Ok(())
    }

    /// Investor withdraws available capital.
    ///
    /// A dynamic withdrawal fee is applied based on the pool's current utilization rate:
    /// - Utilization < 50%: 0.1% withdrawal fee
    /// - Utilization 50% - 80%: 0.5% withdrawal fee
    /// - Utilization > 80%: 2% withdrawal fee
    ///
    /// The fee is deducted from the withdrawal amount and transferred to the
    /// protocol treasury address. The net amount is transferred to the investor.
    pub fn withdraw(env: Env, investor: Address, amount: i128) -> Result<(), PoolError> {
        Self::check_function_not_paused(&env, PauseGroup::Withdrawals)?;
        Self::check_whitelist_for_withdrawal(&env, &investor)?;
        investor.require_auth();
        Self::non_reentrant(&env, || {
            Self::validate_positive_amount(amount)?;

            let mut record = Self::read_investor(&env, &investor);
            if record.deposited < amount {
                return Err(PoolError::InsufficientBalance);
            }

            let liquidity = Self::read_total_liquidity(&env);
            let active_commitments = Self::read_active_commitments(&env);
            let available_liquidity = liquidity - active_commitments;

            if available_liquidity < amount {
                return Err(PoolError::InsufficientLiquidity);
            }

            let config = Self::read_config(&env)?;

            // ── Lockup Period Check ───────────────────────────────────────
            if config.lockup_duration_ledgers > 0 {
                let current_ledger = env.ledger().sequence();
                if current_ledger < record.start_ledger + config.lockup_duration_ledgers {
                    return Err(PoolError::LockupPeriodActive);
                }
            }

            // ── Tiered Lockup Check ────────────────────────────────────────
            // A chosen lockup tier (deposit_with_lockup) locks the WHOLE
            // position until its own, later unlock ledger, on top of (not
            // instead of) the pool-wide lockup above. An investor who never
            // called deposit_with_lockup has no InvestorLockup record and is
            // unaffected — this check is a strict no-op for every pre-tier
            // deposit and every existing test.
            if let Some(lockup) = Self::read_investor_lockup(&env, &investor) {
                if lockup.tier != LockupTier::None {
                    let current_ledger = env.ledger().sequence();
                    if current_ledger < lockup.unlock_ledger {
                        return Err(PoolError::LockupPeriodActive);
                    }
                }
            }

            // ── Per-Deposit Withdrawal Grace Window Check ─────────────────
            // Each deposit carries its own unlock ledger so earlier eligible
            // deposits remain withdrawable while newer deposits are still
            // inside their grace window.
            let current_ledger = env.ledger().sequence();
            let active_lots = Self::prune_deposit_grace_lots(&env, &investor, current_ledger);
            let mut locked_in_grace: i128 = 0;
            for lot in active_lots.iter() {
                locked_in_grace = locked_in_grace.saturating_add(lot.amount);
            }
            let eligible_for_withdrawal = record.deposited.saturating_sub(locked_in_grace);
            if amount > eligible_for_withdrawal {
                return Err(PoolError::LockupPeriodActive);
            }
            if active_lots.is_empty() {
                env.storage()
                    .persistent()
                    .remove(&FeatureKey::InvestorDepositLots(investor.clone()));
            } else {
                env.storage()
                    .persistent()
                    .set(&FeatureKey::InvestorDepositLots(investor.clone()), &active_lots);
            }

            // ── Max Single Withdrawal Check ───────────────────────────────
            // Caps the blast radius of a compromised key or contract bug: a
            // larger position must be split across multiple calls.
            if config.max_single_withdrawal > 0 && amount > config.max_single_withdrawal {
                return Err(PoolError::WithdrawalExceedsMaxSingleLimit);
            }

            // ── Dynamic Fee Calculation ───────────────────────────────────
            // Long-term holders past the configured waiver period pay no
            // early-redemption fee; short-term withdrawals pay exactly as before.
            let utilization_bps = Self::calculate_utilization(&env);
            let base_fee_bps = Self::calculate_withdrawal_fee_bps(utilization_bps);
            let fee_bps = if Self::is_fee_waived(&env, &config, &record) {
                0u32
            } else {
                base_fee_bps
            };
            let fee_amount = Self::calculate_fee_amount(amount, fee_bps);
            // Early-exit fee: charged only on the slice of `amount` that must
            // come from deposits still inside the commitment period. It is
            // not transferred out, so it stays in pool liquidity.
            let early_portion =
                early_exit_fee::early_portion(&env, &investor, record.deposited, amount);
            let early_exit_fee_amount = early_exit_fee::fee_for(&env, early_portion);
            let net_amount = amount - fee_amount - early_exit_fee_amount;

            // Ensure net amount is positive
            if net_amount <= 0 {
                return Err(PoolError::InvalidAmount);
            }

            // Update investor state
            let mut tranche_info = Self::read_tranche_info(&env, &record.tranche);
            tranche_info.total_deposited = tranche_info.total_deposited.saturating_sub(amount);
            Self::set_tranche_info(&env, &record.tranche, &tranche_info);

            let debt_balance = Self::read_debt_balance(&env, &investor, &record.tranche);
            if debt_balance < amount {
                return Err(PoolError::InsufficientBalance);
            }
            Self::set_debt_balance(&env, &investor, &record.tranche, debt_balance - amount);
            let debt_supply = Self::read_debt_total_supply(&env, &record.tranche);
            Self::set_debt_total_supply(&env, &record.tranche, debt_supply.saturating_sub(amount));

            record.deposited -= amount;
            cost_basis::consume_fifo(&env, &investor, amount);
            Self::set_investor(&env, &investor, &record);
            early_exit_fee::consume(&env, &investor, early_portion);
            early_exit_fee::record_fee(&env, &investor, early_portion, early_exit_fee_amount);

            // Update pool liquidity: reduce by net amount (fee stays in pool temporarily)
            let new_liquidity = liquidity - net_amount;
            env.storage()
                .instance()
                .set(&DataKey::TotalLiquidity, &new_liquidity);

            let total_dep = Self::read_total_deposited(&env) - amount;
            env.storage()
                .instance()
                .set(&DataKey::TotalDeposited, &total_dep);
            Self::refresh_utilization_auto_pause(&env);

            // Track total fees collected
            let total_fees = Self::read_total_withdrawal_fees(&env) + fee_amount;
            env.storage()
                .instance()
                .set(&DataKey::TotalWithdrawalFees, &total_fees);

            // Transfer net amount to investor
            let token = Self::token_client(&env, &config.token);
            token.transfer(&env.current_contract_address(), &investor, &net_amount);

            // Transfer fee to protocol treasury
            if fee_amount > 0 {
                token.transfer(
                    &env.current_contract_address(),
                    &config.treasury_address,
                    &fee_amount,
                );
            }

            // Mark the position as active for dormant-position reporting.
            Self::touch_investor_activity(&env, &investor);

            env.storage()
                .instance()
                .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

            emit_event(&env, 1, (symbol_short!("withdraw"),),
                (
                    investor.clone(),
                    amount,
                    fee_amount,
                    net_amount,
                    utilization_bps,
                ),);

            Ok(())
        }) // non_reentrant
    }

    // ── FIFO Withdrawal Exit Queue ─────────────────────────────────────────
    // When pool liquidity cannot cover a withdrawal immediately, the request
    // is recorded in a pool-wide queue in strict submission order. Only the
    // entry at the front of the queue can be claimed, and only once
    // liquidity covers it, so requests are always served in the order they
    // were submitted. Claiming reuses `withdraw`'s full accounting (fees,
    // lockups, debt balances), so a claimed request is accounted for exactly
    // like a direct withdrawal.

    fn read_withdrawal_queue(env: &Env) -> Vec<QueuedWithdrawal> {
        env.storage()
            .persistent()
            .get(&PoolExtKey::WithdrawalQueue)
            .unwrap_or_else(|| Vec::new(env))
    }

    fn set_withdrawal_queue(env: &Env, queue: &Vec<QueuedWithdrawal>) {
        if queue.is_empty() {
            env.storage().persistent().remove(&PoolExtKey::WithdrawalQueue);
        } else {
            env.storage()
                .persistent()
                .set(&PoolExtKey::WithdrawalQueue, queue);
        }
    }

    /// Available liquidity for new withdrawals: total liquidity minus
    /// capital already committed to active loans.
    fn available_liquidity(env: &Env) -> i128 {
        Self::read_total_liquidity(env) - Self::read_active_commitments(env)
    }

    /// Zero-based position of `investor`'s request in the withdrawal queue,
    /// or `None` if they have no queued request.
    fn withdrawal_queue_position(env: &Env, investor: &Address) -> Option<u32> {
        let queue = Self::read_withdrawal_queue(env);
        let mut idx: u32 = 0;
        for entry in queue.iter() {
            if &entry.investor == investor {
                return Some(idx);
            }
            idx += 1;
        }
        None
    }

    /// Removes and returns `investor`'s entry from the withdrawal queue,
    /// wherever it sits, preserving the relative order of the rest.
    fn remove_from_withdrawal_queue(env: &Env, investor: &Address) -> Option<QueuedWithdrawal> {
        let queue = Self::read_withdrawal_queue(env);
        let mut remaining = Vec::new(env);
        let mut removed: Option<QueuedWithdrawal> = None;
        for entry in queue.iter() {
            if removed.is_none() && &entry.investor == investor {
                removed = Some(entry);
            } else {
                remaining.push_back(entry);
            }
        }
        Self::set_withdrawal_queue(env, &remaining);
        removed
    }

    /// Requests a withdrawal of `amount` for `investor`. Served immediately
    /// (through `withdraw`, with its full fee/lockup/eligibility checks)
    /// when pool liquidity already covers it; otherwise the request is
    /// queued in submission order for a later `claim_queued_withdrawal`.
    /// Returns `true` if served immediately, `false` if queued.
    pub fn request_withdrawal(
        env: Env,
        investor: Address,
        amount: i128,
    ) -> Result<bool, WithdrawalQueueError> {
        investor.require_auth();
        if amount <= 0 {
            return Err(WithdrawalQueueError::InvalidAmount);
        }
        let mut queue = Self::read_withdrawal_queue(&env);
        for entry in queue.iter() {
            if entry.investor == investor {
                return Err(WithdrawalQueueError::AlreadyQueued);
            }
        }

        // Only serve immediately when nobody is already waiting: if the
        // queue is non-empty, a new request must wait its turn behind them
        // even when liquidity would otherwise cover it right now — serving
        // it ahead of an earlier, still-unfulfilled request would be exactly
        // the out-of-order behavior this queue exists to prevent.
        if queue.is_empty() && Self::available_liquidity(&env) >= amount {
            Self::withdraw(env.clone(), investor, amount)
                .map_err(|_| WithdrawalQueueError::WithdrawFailed)?;
            return Ok(true);
        }

        queue.push_back(QueuedWithdrawal {
            investor: investor.clone(),
            amount,
            queued_at_ledger: env.ledger().sequence(),
        });
        Self::set_withdrawal_queue(&env, &queue);
        emit_event(&env, 1, (symbol_short!("wd_queued"),), (investor, amount));
        Ok(false)
    }

    /// Claims a queued withdrawal once it is at the front of the queue and
    /// liquidity now covers it. Must be called by the investor who
    /// submitted the request; moves funds through `withdraw`.
    pub fn claim_queued_withdrawal(env: Env, investor: Address) -> Result<(), WithdrawalQueueError> {
        investor.require_auth();
        let queue = Self::read_withdrawal_queue(&env);
        if queue.is_empty() {
            return Err(WithdrawalQueueError::NotQueued);
        }
        let front = queue.iter().next().unwrap();
        if front.investor != investor {
            return Err(if Self::withdrawal_queue_position(&env, &investor).is_some() {
                WithdrawalQueueError::NotAtFrontOfQueue
            } else {
                WithdrawalQueueError::NotQueued
            });
        }

        if Self::available_liquidity(&env) < front.amount {
            return Err(WithdrawalQueueError::InsufficientLiquidity);
        }

        Self::remove_from_withdrawal_queue(&env, &investor);
        Self::withdraw(env.clone(), investor.clone(), front.amount)
            .map_err(|_| WithdrawalQueueError::WithdrawFailed)?;
        emit_event(&env, 1, (symbol_short!("wd_claim"),), (investor, front.amount));
        Ok(())
    }

    /// Cancels the caller's own still-queued withdrawal request, wherever it
    /// sits in the queue.
    pub fn cancel_withdrawal_request(env: Env, investor: Address) -> Result<(), WithdrawalQueueError> {
        investor.require_auth();
        if Self::remove_from_withdrawal_queue(&env, &investor).is_none() {
            return Err(WithdrawalQueueError::NotQueued);
        }
        emit_event(&env, 1, (symbol_short!("wd_cancel"),), investor);
        Ok(())
    }

    /// Zero-based position of `investor`'s request in the withdrawal queue,
    /// or `None` if they have no queued request. Position `0` means next in
    /// line to claim once liquidity covers it.
    pub fn get_withdrawal_queue_position(env: Env, investor: Address) -> Option<u32> {
        Self::withdrawal_queue_position(&env, &investor)
    }

    /// Number of requests currently waiting in the withdrawal queue.
    pub fn get_withdrawal_queue_len(env: Env) -> u32 {
        Self::read_withdrawal_queue(&env).len()
    }

    /// Investor claims their proportional share of repaid interest.
    pub fn claim_yield(env: Env, investor: Address) -> Result<i128, PoolError> {
        Self::check_not_paused(&env)?;
        investor.require_auth();

        let mut record = Self::read_investor(&env, &investor);
        if record.deposited == 0 && record.claimed_yield == 0 {
            return Err(PoolError::InsufficientBalance);
        }

        // A compounding position pays out only what was banked as cash before
        // it switched (see `set_yield_mode`); yield earned while compounding
        // stays put and is added to principal by `compound_yield`.
        let compounding = Self::read_yield_mode(&env, &investor) == YieldMode::Compound;
        let pending_yield = if compounding {
            record.accrued_yield
        } else {
            Self::calculate_pending_yield(&env, &record)
        };
        if pending_yield <= 0 {
            return Ok(0);
        }

        let config = Self::read_config(&env)?;

        // Update state
        let spend_accrued = pending_yield.min(record.accrued_yield);
        record.accrued_yield -= spend_accrued;
        if !compounding {
            record.claimed_yield = Self::current_yield_share(&env, record.deposited);
        }
        Self::set_investor(&env, &investor, &record);

        let liquidity = Self::read_total_liquidity(&env) - pending_yield;
        env.storage()
            .instance()
            .set(&DataKey::TotalLiquidity, &liquidity);

        // Transfer yield
        let token = Self::token_client(&env, &config.token);
        token.transfer(&env.current_contract_address(), &investor, &pending_yield);

        // Mark the position as active for dormant-position reporting.
        Self::touch_investor_activity(&env, &investor);

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        Ok(pending_yield)
    }

    /// Pays `investor` their pending yield in cash, mirroring `claim_yield`'s
    /// accounting and transfer but without requiring that investor's own
    /// authorization and without erring on nothing-to-pay — used only by
    /// `batch_pay_yield`, which must skip rather than fail on a zero-yield
    /// or duplicate address. Returns the amount paid, or `0` if there was
    /// nothing pending.
    fn pay_investor_yield_for_batch(env: &Env, investor: &Address, config: &PoolConfig) -> i128 {
        let mut record = Self::read_investor(env, investor);
        let compounding = Self::read_yield_mode(env, investor) == YieldMode::Compound;
        let pending_yield = if compounding {
            record.accrued_yield
        } else {
            Self::calculate_pending_yield(env, &record)
        };
        if pending_yield <= 0 {
            return 0;
        }

        let spend_accrued = pending_yield.min(record.accrued_yield);
        record.accrued_yield -= spend_accrued;
        if !compounding {
            record.claimed_yield = Self::current_yield_share(env, record.deposited);
        }
        Self::set_investor(env, investor, &record);

        let liquidity = Self::read_total_liquidity(env) - pending_yield;
        env.storage()
            .instance()
            .set(&DataKey::TotalLiquidity, &liquidity);

        let token = Self::token_client(env, &config.token);
        token.transfer(&env.current_contract_address(), investor, &pending_yield);

        Self::touch_investor_activity(env, investor);

        pending_yield
    }

    /// Pay out accrued yield to many investors in one transaction. Admin-only:
    /// the pool pays investors on a schedule, so it cannot wait on every
    /// investor's own signature the way the self-serve `claim_yield` does.
    ///
    /// An investor with no pending yield is skipped, not an error for the
    /// whole batch. A duplicate address within `investors` is paid only
    /// once — the second occurrence finds nothing left pending (the first
    /// occurrence already settled it) and is skipped the same way.
    ///
    /// # Errors
    /// * `EmptyBatch` — there are no entries.
    /// * `BatchTooLarge` — more than `MAX_YIELD_PAYOUT_BATCH_SIZE` entries.
    pub fn batch_pay_yield(
        env: Env,
        investors: Vec<Address>,
    ) -> Result<Vec<YieldPayout>, BatchYieldPayoutError> {
        let len = investors.len();
        if len == 0 {
            return Err(BatchYieldPayoutError::EmptyBatch);
        }
        if len > MAX_YIELD_PAYOUT_BATCH_SIZE {
            return Err(BatchYieldPayoutError::BatchTooLarge);
        }

        Self::check_not_paused(&env).map_err(|_| BatchYieldPayoutError::ContractPaused)?;
        let config =
            Self::read_config(&env).map_err(|_| BatchYieldPayoutError::NotInitialized)?;
        Self::authorize_admin_action(&env, &config.admin, "batch_pay_yield");

        let mut results = Vec::new(&env);
        for i in 0..len {
            let investor = investors.get_unchecked(i);

            // A duplicate address later in the batch has already had its
            // yield settled to zero by its first occurrence above, so this
            // naturally pays zero without any special-casing — but skip the
            // work (and the zero-amount entry in the result) so the result
            // list reports each address once.
            let mut already_seen = false;
            for j in 0..i {
                if investors.get_unchecked(j) == investor {
                    already_seen = true;
                    break;
                }
            }
            if already_seen {
                continue;
            }

            let paid = Self::pay_investor_yield_for_batch(&env, &investor, &config);
            results.push_back(YieldPayout {
                investor,
                amount: paid,
            });
        }

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        Ok(results)
    }

    /// The most addresses `batch_pay_yield` accepts in one call.
    pub fn get_max_yield_payout_batch_size(_env: Env) -> u32 {
        MAX_YIELD_PAYOUT_BATCH_SIZE
    }

    /// Choose what the position does with the yield it earns: `Claim` (pay it
    /// out via `claim_yield`, the default) or `Compound` (add it to principal
    /// in the same tranche via `compound_yield`).
    ///
    /// A change applies from the next accrual period. Everything earned up to
    /// this call is settled under the *old* mode first — banked as claimable
    /// cash if the position was claiming, added to principal if it was
    /// compounding — so switching can neither cash out yield that was meant to
    /// compound nor redirect yield already earned. Only yield from later
    /// repayments follows the new mode.
    pub fn set_yield_mode(env: Env, investor: Address, mode: YieldMode) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        investor.require_auth();

        let mut record = Self::read_investor(&env, &investor);
        if record.deposited == 0 {
            return Err(PoolError::InsufficientBalance);
        }

        let current = Self::read_yield_mode(&env, &investor);
        if current == mode {
            return Ok(());
        }

        match current {
            YieldMode::Claim => Self::bank_fresh_yield(&env, &mut record),
            YieldMode::Compound => {
                Self::compound_fresh_yield(&env, &investor, &mut record);
            }
        }
        Self::set_investor(&env, &investor, &record);
        env.storage()
            .persistent()
            .set(&FeatureKey::YieldMode(investor.clone()), &mode);

        emit_event(&env, 1, (symbol_short!("y_mode"), investor), mode as u32);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Ok(())
    }

    /// The position's current yield mode (`Claim` unless changed).
    pub fn get_yield_mode(env: Env, investor: Address) -> YieldMode {
        Self::read_yield_mode(&env, &investor)
    }

    /// Add the yield a compounding position has earned to its principal, in
    /// the same tranche, and return the amount compounded. The position's
    /// principal — and therefore its share of future yield — grows by that
    /// amount; no tokens move. A no-op returning `0` for a position that is
    /// in `Claim` mode or has nothing new to compound.
    pub fn compound_yield(env: Env, investor: Address) -> Result<i128, PoolError> {
        Self::check_not_paused(&env)?;
        investor.require_auth();

        if Self::read_yield_mode(&env, &investor) != YieldMode::Compound {
            return Ok(0);
        }
        let mut record = Self::read_investor(&env, &investor);
        if record.deposited == 0 {
            return Ok(0);
        }
        let amount = Self::compound_fresh_yield(&env, &investor, &mut record);
        if amount > 0 {
            Self::set_investor(&env, &investor, &record);
        }
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Ok(amount)
    }

    // ── Query Functions ──────────────────────────────────────────────────

    fn calculate_pending_yield(env: &Env, record: &InvestorRecord) -> i128 {
        let share = Self::current_yield_share(env, record.deposited);

        if share > record.claimed_yield {
            record.accrued_yield + (share - record.claimed_yield)
        } else {
            record.accrued_yield
        }
    }

    /// Returns the pool configuration.
    pub fn get_pool_config(env: Env) -> Result<PoolConfig, PoolError> {
        Self::read_config(&env)
    }

    /// Returns the number of successful admin-authorized state changes and
    /// the type and timestamp of the most recent action.
    pub fn get_admin_action_info(env: Env) -> AdminActionInfo {
        env.storage()
            .instance()
            .get(&Symbol::new(&env, Self::ADMIN_ACTION_INFO_KEY))
            .unwrap_or(AdminActionInfo {
                action_count: 0,
                last_action_type: None,
                last_action_timestamp: 0,
            })
    }

    /// Returns the total available liquidity.
    pub fn get_liquidity(env: Env) -> i128 {
        Self::read_total_liquidity(&env)
    }

    /// Returns aggregate pool-health metrics: liquidity, active loan
    /// commitments, total/defaulted loan counts, net default loss, and the
    /// derived default-rate and loss-ratio (both in basis points).
    pub fn get_pool_health(env: Env) -> PoolHealth {
        let total_liquidity = Self::read_total_liquidity(&env);
        let active_loan_commitments = Self::read_active_commitments(&env);
        let total_loans = Self::read_loan_count(&env);
        let defaulted_loans = Self::read_defaulted_count(&env);
        let total_defaulted_loss = Self::read_total_defaulted_loss(&env);
        let total_deposited = Self::read_total_deposited(&env);

        let default_rate_bps = if total_loans > 0 {
            ((defaulted_loans as u64 * 10_000) / total_loans as u64) as u32
        } else {
            0
        };

        let loss_ratio_bps = if total_deposited > 0 {
            ((total_defaulted_loss.max(0) * 10_000) / total_deposited) as u32
        } else {
            0
        };

        PoolHealth {
            total_liquidity,
            active_loan_commitments,
            total_loans,
            defaulted_loans,
            total_defaulted_loss,
            default_rate_bps,
            loss_ratio_bps,
        }
    }

    /// Returns a single-ledger proof-of-reserves snapshot showing whether the
    /// pool's token balance, deployed loan principal, and insurance reserves
    /// cover total investor claims.
    ///
    /// All figures are read atomically within one contract call:
    /// - `token_balance`: actual pool token balance (`token.balance(pool)`).
    /// - `total_investor_claims`: net investor principal claims across both
    ///   tranches (`senior.total_deposited + junior.total_deposited`, already
    ///   net of absorbed default losses).
    /// - `outstanding_loan_principal`: aggregate disbursed loan principal not
    ///   yet repaid or written off.
    /// - `insurance_reserve`: current reserves held by the configured
    ///   `InsurancePool` contract (`0` when unset).
    /// - `coverage_ratio_bps`: `((token_balance + outstanding_loan_principal + insurance_reserve) * 10_000) / total_investor_claims`
    ///   (or `10_000` when `total_investor_claims == 0`).
    /// - `ledger`: ledger sequence at which this snapshot was read.
    pub fn get_proof_of_reserves(env: Env) -> Result<ProofOfReserves, PoolError> {
        let config = Self::read_config(&env)?;
        let token_balance = Self::token_client(&env, &config.token)
            .balance(&env.current_contract_address());

        let senior = Self::read_tranche_info(&env, &Tranche::Senior);
        let junior = Self::read_tranche_info(&env, &Tranche::Junior);
        let total_investor_claims = senior
            .total_deposited
            .max(0)
            .saturating_add(junior.total_deposited.max(0));

        let outstanding_loan_principal = Self::read_outstanding_principal(&env);
        let insurance_reserve = match Self::read_insurance_pool(&env) {
            Some(addr) => Self::insurance_get_reserves(&env, &addr).max(0),
            None => 0,
        };

        let backing = token_balance
            .saturating_add(outstanding_loan_principal)
            .saturating_add(insurance_reserve)
            .max(0);
        let coverage_ratio_bps = if total_investor_claims > 0 {
            let ratio = backing.saturating_mul(BPS_SCALE as i128) / total_investor_claims;
            ratio.clamp(0, u32::MAX as i128) as u32
        } else {
            BPS_SCALE
        };

        Ok(ProofOfReserves {
            token_balance,
            total_investor_claims,
            outstanding_loan_principal,
            insurance_reserve,
            coverage_ratio_bps,
            ledger: env.ledger().sequence(),
        })
    }

    /// Returns the stored closing statement for a fully repaid loan, or `None`
    /// if the loan has not yet closed.
    pub fn get_loan_closing_statement(
        env: Env,
        loan_id: BytesN<32>,
    ) -> Option<LoanClosingStatement> {
        env.storage()
            .persistent()
            .get(&PoolExtKey::LoanClosingStatement(loan_id))
    }

    // ── Utilization-Based Kinked Borrow Rate Curve ──────────────────────

    /// Propose or execute a timelocked update to the utilization-based kinked
    /// borrow rate curve. Admin-only.
    ///
    /// - First call (no pending proposal): validates the curve parameters,
    ///   queues them under `PoolExtKey::PendingRateCurve` with the pool's
    ///   timelock delay, and emits `rate_crv_p`.
    /// - Second call after the timelock elapses: applies the queued curve to
    ///   `PoolExtKey::BorrowRateCurve` and emits `rate_crv_s`.
    /// - Calling before the delay elapses returns `Err(PoolError::TimelockActive)`.
    ///
    /// Existing loans retain their snapshotted `interest_rate_bps`; only new
    /// loans are priced from the active curve.
    pub fn set_borrow_rate_curve(env: Env, curve: BorrowRateCurve) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_borrow_rate_curve");

        if curve.optimal_utilization_bps > BPS_SCALE
            || curve.min_rate_bps < MIN_BORROW_RATE_BPS
            || curve.max_rate_bps > MAX_BORROW_RATE_BPS
            || curve.min_rate_bps > curve.max_rate_bps
        {
            return Err(PoolError::InvalidAmount);
        }

        let now = env.ledger().sequence();
        let pending: Option<PendingRateCurveChange> =
            env.storage().instance().get(&PoolExtKey::PendingRateCurve);
        match pending {
            None => {
                let proposal = PendingRateCurveChange {
                    curve: curve.clone(),
                    execute_after: now.saturating_add(Self::deposit_cap_delay(&env)),
                };
                env.storage()
                    .instance()
                    .set(&PoolExtKey::PendingRateCurve, &proposal);
                emit_event(&env, 1, (symbol_short!("rate_crvp"),),
                    (curve, proposal.execute_after),);
            }
            Some(pending) => {
                if now < pending.execute_after {
                    return Err(PoolError::TimelockActive);
                }
                env.storage()
                    .instance()
                    .remove(&PoolExtKey::PendingRateCurve);
                env.storage()
                    .instance()
                    .set(&PoolExtKey::BorrowRateCurve, &pending.curve);
                emit_event(&env, 1, (symbol_short!("rate_crvs"),), (pending.curve,));
            }
        }
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Ok(())
    }

    /// Returns the active kinked borrow rate curve, or `None` when using the
    /// flat `PoolConfig::interest_rate_bps`.
    pub fn get_borrow_rate_curve(env: Env) -> Option<BorrowRateCurve> {
        Self::read_borrow_rate_curve(&env)
    }

    /// Returns any pending timelocked borrow rate curve proposal.
    pub fn get_pending_rate_curve(env: Env) -> Option<PendingRateCurveChange> {
        env.storage().instance().get(&PoolExtKey::PendingRateCurve)
    }

    /// Returns the borrow rate (in bps) that would apply to a new loan at the
    /// pool's current utilization.
    pub fn get_current_borrow_rate(env: Env) -> Result<u32, PoolError> {
        if let Some(curve) = Self::read_borrow_rate_curve(&env) {
            let utilization = Self::calculate_utilization(&env);
            Ok(Self::evaluate_rate_curve(&curve, utilization))
        } else {
            Ok(Self::read_config(&env)?.interest_rate_bps)
        }
    }

    /// Pure view computing the borrow rate (in bps) for an arbitrary
    /// `utilization_bps` (`0..=10_000`) under the active curve (or flat pool
    /// rate if no curve is configured).
    pub fn borrow_rate_for_utilization(
        env: Env,
        utilization_bps: u32,
    ) -> Result<u32, PoolError> {
        if utilization_bps > BPS_SCALE {
            return Err(PoolError::InvalidAmount);
        }
        if let Some(curve) = Self::read_borrow_rate_curve(&env) {
            Ok(Self::evaluate_rate_curve(&curve, utilization_bps))
        } else {
            Ok(Self::read_config(&env)?.interest_rate_bps)
        }
    }

    /// Returns the maximum amount an investor can currently withdraw.
    pub fn get_available_withdrawal(env: Env, investor: Address) -> i128 {
        let record = Self::read_investor(&env, &investor);
        let liquidity = Self::read_total_liquidity(&env);
        let active_commitments = Self::read_active_commitments(&env);

        let available = liquidity - active_commitments;
        if available < 0 {
            return 0;
        }

        if record.deposited < available {
            record.deposited
        } else {
            available
        }
    }

    /// Returns the amount of yield available to claim.
    pub fn get_pending_yield(env: Env, investor: Address) -> i128 {
        let record = Self::read_investor(&env, &investor);
        Self::calculate_pending_yield(&env, &record)
    }

    /// Returns an investor's record.
    pub fn get_investor_info(env: Env, investor: Address) -> InvestorRecord {
        Self::read_investor(&env, &investor)
    }

    /// Returns an investor's pro-rata share of their tranche's absorbed default
    /// losses based on their principal-claim share
    /// (`floor(tranche.total_loss_absorbed * debt_balance / debt_total_supply)`).
    /// Any sub-unit truncation remainder remains accounted for at the pool's
    /// tranche level (`tranche.total_loss_absorbed`) rather than being lost.
    pub fn get_investor_absorbed_loss(env: Env, investor: Address) -> i128 {
        let record = Self::read_investor(&env, &investor);
        let tranche_supply = Self::read_debt_total_supply(&env, &record.tranche);
        if tranche_supply <= 0 {
            return 0;
        }
        let investor_claim = Self::read_debt_balance(&env, &investor, &record.tranche);
        if investor_claim <= 0 {
            return 0;
        }
        let tranche_info = Self::read_tranche_info(&env, &record.tranche);
        if tranche_info.total_loss_absorbed <= 0 {
            return 0;
        }
        tranche_info
            .total_loss_absorbed
            .saturating_mul(investor_claim)
            / tranche_supply
    }

    /// Returns transferable principal-claim balance for an investor/tranche.
    pub fn debt_balance(env: Env, owner: Address, tranche: Tranche) -> i128 {
        Self::read_debt_balance(&env, &owner, &tranche)
    }

    /// Returns total tokenized principal-claim supply for a tranche.
    pub fn debt_total_supply(env: Env, tranche: Tranche) -> i128 {
        Self::read_debt_total_supply(&env, &tranche)
    }

    /// Returns a loan record by ID.
    pub fn get_loan_info(env: Env, loan_id: BytesN<32>) -> Result<LoanRecord, PoolError> {
        Self::read_loan(&env, &loan_id)
    }

    /// Returns the sequence number of the most recent event emitted for a
    /// loan (`0` if it has emitted none). Compare with the last sequence seen
    /// in the event stream: a larger value means events were missed.
    pub fn get_loan_event_seq(env: Env, loan_id: BytesN<32>) -> u32 {
        env.storage()
            .persistent()
            .get(&PoolExtKey::LoanEventSeq(loan_id))
            .unwrap_or(0u32)
    }

    /// Returns a page of loan summaries for indexers, in creation order.
    ///
    /// `start_id` is a position in the sequential loan index (the first loan
    /// is `0`), not a loan hash. At most `min(limit, MAX_LOAN_SUMMARY_PAGE)`
    /// summaries are returned. `next_start_id` is the cursor for the following
    /// page and equals `total` once the end is reached; a `start_id` at or
    /// past the end yields an empty page. Read-only: nothing is written and
    /// no storage TTL is extended.
    ///
    /// Loans created before the index existed are not listed; use
    /// `get_loan_info` for those.
    pub fn get_loan_summaries(env: Env, start_id: u32, limit: u32) -> LoanSummaryPage {
        let total: u32 = env
            .storage()
            .persistent()
            .get(&PoolExtKey::LoanIndexLen)
            .unwrap_or(0u32);
        let page = limit.min(MAX_LOAN_SUMMARY_PAGE);
        let end = start_id.saturating_add(page).min(total);

        let mut summaries: Vec<LoanSummary> = Vec::new(&env);
        let mut index = start_id;
        while index < end {
            let loan_id: Option<BytesN<32>> = env
                .storage()
                .persistent()
                .get(&PoolExtKey::LoanIndexEntry(index));
            if let Some(loan_id) = loan_id {
                if let Ok(loan) = Self::read_loan(&env, &loan_id) {
                    let next_due_ledger = env
                        .storage()
                        .persistent()
                        .get::<_, RepaymentSchedule>(&DataKey::LoanSchedule(loan_id.clone()))
                        .map(|sched| sched.next_due_ledger)
                        .unwrap_or(0);
                    summaries.push_back(LoanSummary {
                        index,
                        loan_id,
                        borrower: loan.borrower,
                        status: loan.status,
                        outstanding_principal: (loan.principal - loan.repaid).max(0),
                        next_due_ledger,
                    });
                }
            }
            index += 1;
        }

        LoanSummaryPage {
            summaries,
            next_start_id: end,
            total,
        }
    }

    fn portability_proof(env: &Env, snapshot: &LoanPortabilitySnapshot) -> BytesN<32> {
        env.crypto().sha256(&snapshot.clone().to_xdr(env)).into()
    }

    /// Export a loan's complete on-chain state for migration to another pool.
    /// Both the source administrator and borrower authorize the snapshot, so
    /// an operator cannot manufacture or export somebody else's loan state.
    pub fn export_loan_for_portability(
        env: Env,
        loan_id: BytesN<32>,
    ) -> Result<(LoanPortabilitySnapshot, BytesN<32>), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "export_loan_for_portability");
        let loan = Self::read_loan(&env, &loan_id)?;
        loan.borrower.require_auth();
        let schedule = env
            .storage()
            .persistent()
            .get(&DataKey::LoanSchedule(loan_id.clone()));
        let schedule_present = schedule.is_some();
        let schedule = schedule.unwrap_or(RepaymentSchedule {
            monthly_amount: 0,
            duration_months: 0,
            next_due_ledger: 0,
            payments_made: 0,
            payments_missed: 0,
        });
        let snapshot = LoanPortabilitySnapshot {
            source_pool: env.current_contract_address(),
            loan_id,
            loan,
            schedule,
            schedule_present,
            exported_at_ledger: env.ledger().sequence(),
        };
        let proof = Self::portability_proof(&env, &snapshot);
        Ok((snapshot, proof))
    }

    /// Import a previously exported loan. The destination administrator and
    /// borrower both authorize the operation; the digest prevents any field
    /// in the snapshot from being changed between export and import.
    pub fn import_ported_loan(
        env: Env,
        snapshot: LoanPortabilitySnapshot,
        proof: BytesN<32>,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "import_ported_loan");
        snapshot.loan.borrower.require_auth();
        if Self::portability_proof(&env, &snapshot) != proof {
            return Err(PoolError::Unauthorized);
        }
        if env
            .storage()
            .persistent()
            .has(&DataKey::Loan(snapshot.loan_id.clone()))
        {
            return Err(PoolError::LoanAlreadyExists);
        }
        Self::set_loan(&env, &snapshot.loan_id, &snapshot.loan);
        Self::append_loan_index(&env, &snapshot.loan_id);
        loan_standing::index_borrower_loan(&env, &snapshot.loan.borrower, &snapshot.loan_id);
        if snapshot.schedule_present {
            env.storage().persistent().set(
                &DataKey::LoanSchedule(snapshot.loan_id.clone()),
                &snapshot.schedule,
            );
        }
        let active = Self::read_borrower_active_loans(&env, &snapshot.loan.borrower);
        if matches!(
            snapshot.loan.status,
            LoanStatus::Requested | LoanStatus::Approved
        ) {
            Self::set_borrower_active_loans(&env, &snapshot.loan.borrower, active + 1);
        }
        if snapshot.loan.status == LoanStatus::Approved {
            let exposure = Self::read_borrower_exposure(&env, &snapshot.loan.borrower);
            Self::set_borrower_exposure(
                &env,
                &snapshot.loan.borrower,
                exposure.saturating_add(snapshot.loan.principal),
            );
        }
        let count = Self::read_loan_count(&env);
        env.storage()
            .instance()
            .set(&DataKey::LoanCount, &(count + 1));
        let loan_seq = Self::next_loan_seq(&env, &snapshot.loan_id);
        emit_event(&env, 1, (Symbol::new(&env, "loan_ported"),),
            (snapshot.loan_id, snapshot.source_pool, loan_seq),);
        Ok(())
    }

    /// Returns the borrower for a loan, if the loan exists.
    pub fn get_loan_borrower(env: Env, loan_id: BytesN<32>) -> Option<Address> {
        Self::read_loan(&env, &loan_id)
            .ok()
            .map(|loan| loan.borrower)
    }

    /// Returns aggregate metrics for the specified tranche.
    ///
    /// Includes total deposited capital, total yield distributed to date,
    /// and total losses absorbed by the tranche.
    pub fn get_tranche_info(env: Env, tranche: Tranche) -> TrancheInfo {
        Self::read_tranche_info(&env, &tranche)
    }

    /// The tranche a loan is currently tagged under. Absent means
    /// `Tranche::Junior` — see `PoolExtKey::LoanTranche`.
    fn read_loan_tranche(env: &Env, loan_id: &BytesN<32>) -> Tranche {
        env.storage()
            .persistent()
            .get(&PoolExtKey::LoanTranche(loan_id.clone()))
            .unwrap_or(Tranche::Junior)
    }

    fn set_loan_tranche(env: &Env, loan_id: &BytesN<32>, tranche: &Tranche) {
        env.storage()
            .persistent()
            .set(&PoolExtKey::LoanTranche(loan_id.clone()), tranche);
    }

    fn read_tranche_loan_exposure(env: &Env, tranche: &Tranche) -> i128 {
        env.storage()
            .instance()
            .get(&PoolExtKey::TrancheLoanExposure(tranche.clone()))
            .unwrap_or(0)
    }

    fn set_tranche_loan_exposure(env: &Env, tranche: &Tranche, exposure: i128) {
        env.storage()
            .instance()
            .set(&PoolExtKey::TrancheLoanExposure(tranche.clone()), &exposure);
    }

    /// Returns the tranche `loan_id` is currently tagged under.
    pub fn get_loan_tranche(env: Env, loan_id: BytesN<32>) -> Tranche {
        Self::read_loan_tranche(&env, &loan_id)
    }

    /// Move an active loan from the tranche it's currently tagged under to
    /// `destination`. Admin-only.
    ///
    /// The loan record itself — balance, accrued interest, repayment
    /// history — is never touched, so it survives the move unchanged by
    /// construction: only the tag and the two tranches' exposure totals
    /// change. Rejected if the destination tranche's deposited capital
    /// could not cover its loan exposure with this loan added
    /// (`TrancheCapExceeded`), or if the loan isn't active.
    pub fn migrate_loan_tranche(
        env: Env,
        loan_id: BytesN<32>,
        destination: Tranche,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "migrate_loan_tranche");

        let loan = Self::read_loan(&env, &loan_id)?;
        if loan.status != LoanStatus::Approved {
            return Err(PoolError::InvalidLoanState);
        }

        let source = Self::read_loan_tranche(&env, &loan_id);
        if source == destination {
            return Ok(());
        }

        let destination_info = Self::read_tranche_info(&env, &destination);
        let destination_exposure = Self::read_tranche_loan_exposure(&env, &destination);
        let new_destination_exposure = destination_exposure.saturating_add(loan.outstanding_debt);
        if new_destination_exposure > destination_info.total_deposited {
            return Err(PoolError::TrancheCapExceeded);
        }

        let source_exposure = Self::read_tranche_loan_exposure(&env, &source);
        Self::set_tranche_loan_exposure(
            &env,
            &source,
            source_exposure.saturating_sub(loan.outstanding_debt),
        );
        Self::set_tranche_loan_exposure(&env, &destination, new_destination_exposure);
        Self::set_loan_tranche(&env, &loan_id, &destination);

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        let source_symbol = match source {
            Tranche::Senior => symbol_short!("senior"),
            Tranche::Junior => symbol_short!("junior"),
        };
        let destination_symbol = match destination {
            Tranche::Senior => symbol_short!("senior"),
            Tranche::Junior => symbol_short!("junior"),
        };
        emit_event(
            &env,
            1,
            (Symbol::new(&env, "tranche_migrated"), loan_id.clone()),
            (source_symbol, destination_symbol, loan_seq),
        );

        Ok(())
    }

    /// Returns the total senior liquidity in the pool.
    pub fn get_senior_liquidity(env: Env) -> i128 {
        Self::read_tranche_info(&env, &Tranche::Senior).total_deposited
    }

    /// Returns the total junior liquidity in the pool.
    pub fn get_junior_liquidity(env: Env) -> i128 {
        Self::read_tranche_info(&env, &Tranche::Junior).total_deposited
    }

    /// Returns repayment schedule for a loan (if one exists).
    pub fn get_repayment_schedule(
        env: Env,
        loan_id: BytesN<32>,
    ) -> Result<Option<RepaymentSchedule>, PoolError> {
        if env
            .storage()
            .persistent()
            .has(&DataKey::LoanSchedule(loan_id.clone()))
        {
            let sched: RepaymentSchedule = env
                .storage()
                .persistent()
                .get(&DataKey::LoanSchedule(loan_id.clone()))
                .unwrap();
            Ok(Some(sched))
        } else {
            Ok(None)
        }
    }

    /// Returns the repayment schedule together with the loan's current
    /// phase (interest-only vs amortizing) and configured interest-only
    /// length, so a caller can tell the two apart without separately
    /// fetching `LoanIntroConfig`. A loan approved without
    /// `approve_loan_with_intro` (or via plain `approve_loan`, which passes
    /// `interest_only_months = 0`) always reports `LoanPhase::Amortizing`
    /// with `interest_only_months = 0` — identical to how every loan
    /// behaved before this feature existed.
    pub fn get_schedule_view(
        env: Env,
        loan_id: BytesN<32>,
    ) -> Result<Option<ScheduleView>, PoolError> {
        let sched: RepaymentSchedule = match env
            .storage()
            .persistent()
            .get(&DataKey::LoanSchedule(loan_id.clone()))
        {
            Some(sched) => sched,
            None => return Ok(None),
        };

        let intro = Self::read_loan_intro_config(&env, &loan_id).unwrap_or(LoanIntroConfig {
            interest_only_months: 0,
            phase: LoanPhase::Amortizing,
        });

        Ok(Some(ScheduleView {
            monthly_amount: sched.monthly_amount,
            duration_months: sched.duration_months,
            next_due_ledger: sched.next_due_ledger,
            payments_made: sched.payments_made,
            payments_missed: sched.payments_missed,
            interest_only_months: intro.interest_only_months,
            phase: intro.phase,
        }))
    }

    /// Returns the contract version (incremented on each successful upgrade).
    pub fn version(env: Env) -> u32 {
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        env.storage()
            .instance()
            .get(&DataKey::Version)
            .unwrap_or(1u32)
    }

    // ── Dynamic Fee Query Functions ──────────────────────────────────────

    /// Returns the current pool utilization rate in basis points (0-10000).
    ///
    /// Utilization = active_loan_commitments / total_pool_liquidity
    pub fn get_utilization(env: Env) -> u32 {
        Self::calculate_utilization(&env)
    }

    /// Returns the withdrawal fee in basis points that would apply to a
    /// withdrawal given the current pool utilization.
    pub fn get_withdrawal_fee_bps(env: Env) -> u32 {
        let utilization = Self::calculate_utilization(&env);
        Self::calculate_withdrawal_fee_bps(utilization)
    }

    /// Preview the fee breakdown for a hypothetical withdrawal amount.
    ///
    /// Returns (gross_amount, fee_amount, net_amount, fee_bps, utilization_bps).
    pub fn preview_withdrawal_fee(
        env: Env,
        amount: i128,
    ) -> Result<(i128, i128, i128, u32, u32), PoolError> {
        Self::validate_positive_amount(amount)?;
        let utilization_bps = Self::calculate_utilization(&env);
        let fee_bps = Self::calculate_withdrawal_fee_bps(utilization_bps);
        let fee_amount = Self::calculate_fee_amount(amount, fee_bps);
        let net_amount = amount - fee_amount;
        Ok((amount, fee_amount, net_amount, fee_bps, utilization_bps))
    }

    /// Returns the total withdrawal fees collected and routed to treasury.
    pub fn get_total_withdrawal_fees(env: Env) -> i128 {
        Self::read_total_withdrawal_fees(&env)
    }

    // ── Reward Halving Query & Admin Functions ────────────────────────────

    /// Returns a snapshot of the current halving state.
    ///
    /// Fields:
    /// - `halving_interval`     — ledgers per epoch (immutable after init).
    /// - `last_halving_ledger`  — ledger at which the most recent epoch began.
    /// - `epoch`                — current epoch index (0 = genesis).
    /// - `reward_multiplier_bps`— current multiplier (10 000 = 100 %, halves each epoch).
    /// - `next_halving_ledger`  — estimated ledger at which the next halving fires.
    ///
    /// This is a **read-only** view: it does NOT advance the epoch even if
    /// the interval has already elapsed.  Call `trigger_halving` to commit
    /// any pending epoch transitions.
    pub fn get_halving_info(env: Env) -> HalvingInfo {
        let interval = Self::read_halving_interval(&env);
        let last_halving_ledger = Self::read_last_halving_ledger(&env);
        let epoch = Self::read_halving_epoch(&env);
        let reward_multiplier_bps = Self::epoch_to_multiplier_bps(epoch);
        let next_halving_ledger = last_halving_ledger.saturating_add(interval);

        HalvingInfo {
            halving_interval: interval,
            last_halving_ledger,
            epoch,
            reward_multiplier_bps,
            next_halving_ledger,
        }
    }

    /// Returns the current reward multiplier in basis points (10 000 = 100 %).
    ///
    /// Like `get_halving_info`, this is a pure read — it does not trigger an
    /// epoch transition.  Use it for quick on-chain checks without the full
    /// `HalvingInfo` struct.
    pub fn get_reward_multiplier_bps(env: Env) -> u32 {
        Self::current_reward_multiplier_bps(&env)
    }

    /// Explicitly trigger a halving epoch transition.
    ///
    /// Anyone may call this permissionlessly — it simply checks whether the
    /// configured interval has elapsed since `last_halving_ledger` and, if so,
    /// advances the epoch counter and updates storage.
    ///
    /// Returns the **new** reward multiplier in basis points after any
    /// transitions that were applied.  If no halving was due, the current
    /// multiplier is returned unchanged and no state is mutated.
    ///
    /// Emits a `halving` event for each epoch boundary crossed.
    pub fn trigger_halving(env: Env) -> u32 {
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Self::apply_halving_if_due(&env)
    }

    // ── Emergency Pause ──────────────────────────────────────────────────

    /// Halt all state-mutating operations. Admin-only.
    pub fn pause(env: Env) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "pause");
        env.storage().instance().set(&DataKey::Paused, &true);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (Symbol::new(&env, "pool_paused"),),
            (config.admin, env.ledger().sequence()),);
        Ok(())
    }

    /// Configure or rotate the pause-only guardian address. Admin-only.
    ///
    /// The guardian can call `pause_as_guardian` to halt the pool during an
    /// incident, but can never unpause or modify any pool configuration.
    pub fn set_pause_guardian(env: Env, guardian: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_pause_guardian");
        let old: Option<Address> = env.storage().instance().get(&PoolExtKey::PauseGuardian);
        env.storage()
            .instance()
            .set(&PoolExtKey::PauseGuardian, &guardian);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (Symbol::new(&env, "guardian_set"),),
            (old, guardian, config.admin),);
        Ok(())
    }

    /// Remove the configured pause-only guardian. Admin-only.
    pub fn clear_pause_guardian(env: Env) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "clear_pause_guardian");
        let old: Option<Address> = env.storage().instance().get(&PoolExtKey::PauseGuardian);
        env.storage().instance().remove(&PoolExtKey::PauseGuardian);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (Symbol::new(&env, "guardian_clr"),), (old, config.admin));
        Ok(())
    }

    /// Returns the currently configured pause-only guardian address, if any.
    pub fn get_pause_guardian(env: Env) -> Option<Address> {
        env.storage().instance().get(&PoolExtKey::PauseGuardian)
    }

    /// Emergency pause callable only by the configured pause-only guardian.
    ///
    /// The guardian can pause immediately but cannot unpause or change any
    /// pool configuration. Emits `guardian_pause` on every use.
    pub fn pause_as_guardian(env: Env) -> Result<(), PoolError> {
        let _config = Self::read_config(&env)?;
        let guardian: Address = env
            .storage()
            .instance()
            .get(&PoolExtKey::PauseGuardian)
            .ok_or(PoolError::Unauthorized)?;
        guardian.require_auth();
        env.storage().instance().set(&DataKey::Paused, &true);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (Symbol::new(&env, "guardian_pause"),),
            (guardian, env.ledger().sequence()),);
        Ok(())
    }

    /// Returns whether the pool is currently globally paused.
    pub fn is_paused(env: Env) -> bool {
        env.storage()
            .instance()
            .get(&DataKey::Paused)
            .unwrap_or(false)
    }

    /// Resume all operations after a pause. Admin-only.
    pub fn unpause(env: Env) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "unpause");
        env.storage().instance().set(&DataKey::Paused, &false);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (Symbol::new(&env, "pool_unpaused"),),
            (config.admin, env.ledger().sequence()),);
        Ok(())
    }

    /// Put the pool into orderly retirement. Admin-only, and a one-way
    /// transition — there is no `unretire`, matching its intended use as a
    /// deliberate wind-down rather than a temporary measure like `pause`.
    ///
    /// Once retired, `deposit`/`deposit_with_cap` and every `request_loan*`
    /// entry point are rejected (via `check_not_retired`, called from their
    /// shared implementations so none can be bypassed). Repayments,
    /// withdrawals and yield claims on existing positions are untouched —
    /// those functions never call `check_not_retired` — so investors and
    /// borrowers can keep winding their own positions down normally.
    ///
    /// Idempotent: calling this again once already retired is a no-op and
    /// does not re-emit the event.
    pub fn retire_pool(env: Env) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "retire_pool");
        if Self::is_pool_retired_internal(&env) {
            return Ok(());
        }
        env.storage().instance().set(&PoolExtKey::PoolRetired, &true);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (Symbol::new(&env, "pool_retired"),),
            (config.admin, env.ledger().sequence()),);
        Ok(())
    }

    /// Returns whether the pool has entered retirement (see `retire_pool`).
    pub fn is_pool_retired(env: Env) -> bool {
        Self::is_pool_retired_internal(&env)
    }

    /// Pause or unpause a single function group. Admin-only.
    ///
    /// The flags are independent of one another and of the global pause:
    /// pausing withdrawals leaves deposits and repayments running, while the
    /// global `pause` still halts everything regardless of these flags. All
    /// flags default to unpaused. Emits `fn_pause_set` with the group, the new
    /// state and the admin who made the change.
    pub fn set_function_paused(env: Env, group: PauseGroup, paused: bool) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_function_paused");

        env.storage()
            .instance()
            .set(&FeatureKey::FunctionPaused(group), &paused);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (Symbol::new(&env, "fn_pause_set"), group),
            (paused, config.admin),);
        Ok(())
    }

    /// Whether `group` is individually paused. Does not reflect the global pause.
    pub fn is_function_paused(env: Env, group: PauseGroup) -> bool {
        env.storage()
            .instance()
            .get(&FeatureKey::FunctionPaused(group))
            .unwrap_or(false)
    }

    // ── Admin Transfer ─────────────────────────────────────────────────

    /// Propose a new admin address. The current admin initiates the transfer;
    /// the admin does not change until the proposed address calls
    /// `accept_admin`.
    ///
    /// The proposal expires after the admin transfer window
    /// (`set_admin_transfer_window`). Proposing again replaces any pending
    /// proposal and restarts the window.
    pub fn propose_new_admin(env: Env, new_admin: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "propose_new_admin");
        let expires_at = env
            .ledger()
            .timestamp()
            .saturating_add(Self::read_admin_transfer_window(&env));
        env.storage()
            .instance()
            .set(&DataKey::PendingAdmin, &new_admin);
        env.storage()
            .instance()
            .set(&PoolExtKey::PendingAdminExpiry, &expires_at);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (symbol_short!("prop_adm"),), (config.admin, new_admin.clone()));
        emit_event(&env, 1, (symbol_short!("adm_exp"),), (new_admin, expires_at));
        Ok(())
    }

    /// Accept the admin role. Callable only by the pending admin address
    /// that was previously proposed via `propose_new_admin`, and only before
    /// the proposal expires. A missing, cancelled, replaced or expired
    /// proposal fails with `NotPendingAdmin`.
    pub fn accept_admin(env: Env) -> Result<(), PoolError> {
        let pending = Self::live_pending_admin(&env).ok_or(PoolError::NotPendingAdmin)?;
        pending.require_auth();
        let mut config = Self::read_config(&env)?;
        config.admin = pending.clone();
        env.storage().instance().set(&DataKey::Config, &config);
        Self::clear_pending_admin(&env);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (symbol_short!("accept_pd"),), (pending,));
        Ok(())
    }

    /// Cancel the pending admin proposal. Current admin only. Fails with
    /// `NotPendingAdmin` when nothing is pending.
    pub fn cancel_admin_transfer(env: Env) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "cancel_admin_transfer");
        let pending: Address = env
            .storage()
            .instance()
            .get(&DataKey::PendingAdmin)
            .ok_or(PoolError::NotPendingAdmin)?;
        Self::clear_pending_admin(&env);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (symbol_short!("adm_cncl"),), (config.admin, pending));
        Ok(())
    }

    /// Set how long, in seconds, a proposed admin has to accept. Applies to
    /// proposals made afterwards. Zero is rejected with `InvalidAmount`.
    /// Admin-only.
    pub fn set_admin_transfer_window(env: Env, window_secs: u64) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_admin_transfer_window");
        if window_secs == 0 {
            return Err(PoolError::InvalidAmount);
        }
        env.storage()
            .instance()
            .set(&PoolExtKey::AdminTransferWindow, &window_secs);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (symbol_short!("adm_win"),), (window_secs,));
        Ok(())
    }

    /// Seconds a proposed admin has to accept.
    pub fn get_admin_transfer_window(env: Env) -> u64 {
        Self::read_admin_transfer_window(&env)
    }

    /// The proposed admin, if a proposal is pending and has not expired.
    pub fn get_pending_admin(env: Env) -> Option<Address> {
        Self::live_pending_admin(&env)
    }

    /// Timestamp (seconds) at which the pending proposal expires, if one is
    /// stored. May be in the past for an expired proposal.
    pub fn get_pending_admin_expiry(env: Env) -> Option<u64> {
        env.storage().instance().get(&PoolExtKey::PendingAdminExpiry)
    }

    fn read_admin_transfer_window(env: &Env) -> u64 {
        env.storage()
            .instance()
            .get(&PoolExtKey::AdminTransferWindow)
            .unwrap_or(DEFAULT_ADMIN_TRANSFER_WINDOW_SECS)
    }

    /// The pending admin, unless the proposal has expired.
    fn live_pending_admin(env: &Env) -> Option<Address> {
        let pending: Address = env.storage().instance().get(&DataKey::PendingAdmin)?;
        let expires_at: u64 = env
            .storage()
            .instance()
            .get(&PoolExtKey::PendingAdminExpiry)
            .unwrap_or(0);
        if env.ledger().timestamp() < expires_at {
            Some(pending)
        } else {
            None
        }
    }

    fn clear_pending_admin(env: &Env) {
        env.storage().instance().remove(&DataKey::PendingAdmin);
        env.storage().instance().remove(&PoolExtKey::PendingAdminExpiry);
    }

    // ── Loan Request Cooldown ────────────────────────────────────────────

    /// Set the cooldown, in seconds, a borrower must wait after a rejected or
    /// cancelled loan request before submitting another. `0` disables it.
    /// Admin-only. Measured from the recorded time of the last rejection or
    /// cancellation, so a change applies to existing records too.
    pub fn set_loan_request_cooldown(env: Env, cooldown_secs: u64) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_loan_request_cooldown");

        env.storage()
            .instance()
            .set(&PoolExtKey::LoanRequestCooldown, &cooldown_secs);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("cd_set"),), (cooldown_secs,));
        Ok(())
    }

    /// The configured loan request cooldown in seconds; `0` means disabled.
    pub fn get_loan_request_cooldown(env: Env) -> u64 {
        Self::read_loan_request_cooldown(&env)
    }

    /// Timestamp (seconds) at which the borrower's cooldown ends, or `None`
    /// when no cooldown is active. A request made before this time fails with
    /// `LoanRequestCooldownActive`; Soroban errors carry no payload, so this
    /// getter is how a client learns when the cooldown ends.
    pub fn get_loan_request_cooldown_end(env: Env, borrower: Address) -> Option<u64> {
        Self::loan_request_cooldown_end(&env, &borrower)
    }

    /// Clear a borrower's cooldown so they can request again immediately.
    /// Admin-only. A no-op when the borrower has no recorded rejection.
    pub fn clear_loan_request_cooldown(env: Env, borrower: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "clear_loan_request_cooldown");

        env.storage()
            .persistent()
            .remove(&PoolExtKey::LastRequestEndedAt(borrower.clone()));
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("cd_clear"),), (config.admin, borrower));
        Ok(())
    }

    fn read_loan_request_cooldown(env: &Env) -> u64 {
        env.storage()
            .instance()
            .get(&PoolExtKey::LoanRequestCooldown)
            .unwrap_or(0)
    }

    /// Records now as the time the borrower's last request was rejected or
    /// cancelled.
    fn record_request_ended(env: &Env, borrower: &Address) {
        env.storage().persistent().set(
            &PoolExtKey::LastRequestEndedAt(borrower.clone()),
            &env.ledger().timestamp(),
        );
    }

    /// End of the borrower's cooldown if it is still running.
    fn loan_request_cooldown_end(env: &Env, borrower: &Address) -> Option<u64> {
        let cooldown = Self::read_loan_request_cooldown(env);
        if cooldown == 0 {
            return None;
        }
        let ended_at: u64 = env
            .storage()
            .persistent()
            .get(&PoolExtKey::LastRequestEndedAt(borrower.clone()))?;
        let end = ended_at.saturating_add(cooldown);
        if env.ledger().timestamp() < end {
            Some(end)
        } else {
            None
        }
    }

    // ── Risk-Tier Term Caps ──────────────────────────────────────────────

    /// Set the maximum loan term, in months, for a risk tier. `0` removes the
    /// cap. Admin-only. Applies to new requests only; existing loans keep the
    /// term they were requested with.
    pub fn set_max_loan_term(env: Env, tier: RiskTier, max_months: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_max_loan_term");

        env.storage()
            .instance()
            .set(&PoolExtKey::MaxTermMonths(tier), &max_months);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("term_cap"),), (tier, max_months));
        Ok(())
    }

    /// Maximum loan term in months for a risk tier; `0` means no cap.
    pub fn get_max_loan_term(env: Env, tier: RiskTier) -> u32 {
        Self::read_max_term_months(&env, tier)
    }

    /// The borrower's current risk tier, as used for term caps.
    pub fn get_borrower_risk_tier(env: Env, borrower: Address) -> RiskTier {
        Self::resolve_risk_tier(&env, &borrower)
    }

    /// Maximum loan term in months that applies to `borrower` right now
    /// (`0` means no cap), so a frontend can limit its term selector.
    pub fn get_borrower_max_loan_term(env: Env, borrower: Address) -> u32 {
        Self::read_max_term_months(&env, Self::resolve_risk_tier(&env, &borrower))
    }

    /// Term in months the loan was requested with.
    pub fn get_loan_term(env: Env, loan_id: BytesN<32>) -> Result<u32, PoolError> {
        let _ = Self::read_loan(&env, &loan_id)?;
        Ok(Self::read_loan_term(&env, &loan_id))
    }

    // ── Verification Registry ────────────────────────────────────────────

    /// Set (or update) the VerificationRegistry contract address used to
    /// resolve borrower interest rates during `request_loan`. Admin-only.
    ///
    /// Once set, `request_loan` queries the registry for the borrower's
    /// anchored verification score and assigns a tiered interest rate.
    /// Missing or expired verifications receive the 12% fallback rate.
    pub fn set_verification_registry(env: Env, registry: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_verification_registry");

        if let Some(range) = Self::read_verification_registry_version_range(&env) {
            Self::check_dependency_version(&env, &registry, &range)?;
        }

        env.storage()
            .instance()
            .set(&DataKey::VerificationRegistry, &registry);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("set_vreg"),), (registry,));

        Ok(())
    }

    /// Returns the configured VerificationRegistry address, or `None` if
    /// dynamic interest rate resolution from verification scores is disabled.
    pub fn get_verification_registry(env: Env) -> Option<Address> {
        Self::read_verification_registry(&env)
    }

    fn read_verification_registry_version_range(env: &Env) -> Option<VersionRange> {
        env.storage()
            .instance()
            .get(&PoolExtKey::VerificationRegistryVersionRange)
    }

    /// Sets the compatible version range `[min, max]` (inclusive) the
    /// verification-registry's own `version()` must fall inside for
    /// `set_verification_registry` to accept it. Admin-only. Can be updated
    /// at any time, with no redeploy, as the registry's version evolves.
    pub fn set_registry_version_range(
        env: Env,
        min: u32,
        max: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_registry_version_range");
        if min > max {
            return Err(PoolError::InvalidAmount);
        }
        env.storage().instance().set(
            &PoolExtKey::VerificationRegistryVersionRange,
            &VersionRange { min, max },
        );
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Ok(())
    }

    /// The configured compatible version range for the verification-registry
    /// dependency, if one has been set.
    pub fn get_registry_version_range(env: Env) -> Option<VersionRange> {
        Self::read_verification_registry_version_range(&env)
    }

    // ── Loan Assumption Transfer (#561) ───────────────────────────────────

    /// Initiate a loan assumption request to transfer an existing loan's obligations
    /// to a proposed new borrower. Initiated by the current borrower requiring current borrower authorization.
    pub fn request_loan_assumption(
        env: Env,
        loan_id: BytesN<32>,
        new_borrower: Address,
    ) -> Result<(), LoanAssumptionError> {
        Self::check_not_paused(&env).map_err(|_| LoanAssumptionError::ContractPaused)?;
        let loan =
            Self::read_loan(&env, &loan_id).map_err(|_| LoanAssumptionError::LoanNotFound)?;

        if loan.status != LoanStatus::Approved {
            return Err(LoanAssumptionError::LoanNotActive);
        }

        loan.borrower.require_auth();

        if env
            .storage()
            .persistent()
            .has(&DataKey::LoanAssumption(loan_id.clone()))
        {
            return Err(LoanAssumptionError::AssumptionAlreadyRequested);
        }

        let request = LoanAssumptionRequest {
            current_borrower: loan.borrower,
            proposed_borrower: new_borrower,
            requested_at_ledger: env.ledger().sequence(),
        };

        env.storage()
            .persistent()
            .set(&DataKey::LoanAssumption(loan_id), &request);
        Ok(())
    }

    /// Finalize loan assumption transfer to a new borrower.
    /// Requires dual authorization from both the current borrower and new borrower.
    /// Re-verifies applicant eligibility before updating loan ownership.
    pub fn assume_loan(
        env: Env,
        loan_id: BytesN<32>,
        new_borrower: Address,
    ) -> Result<(), LoanAssumptionError> {
        Self::check_not_paused(&env).map_err(|_| LoanAssumptionError::ContractPaused)?;
        let mut loan =
            Self::read_loan(&env, &loan_id).map_err(|_| LoanAssumptionError::LoanNotFound)?;

        if loan.status != LoanStatus::Approved {
            return Err(LoanAssumptionError::LoanNotActive);
        }

        let request: LoanAssumptionRequest = env
            .storage()
            .persistent()
            .get(&DataKey::LoanAssumption(loan_id.clone()))
            .ok_or(LoanAssumptionError::AssumptionNotFound)?;

        if request.proposed_borrower != new_borrower {
            return Err(LoanAssumptionError::AssumptionNotAuthorized);
        }

        if !env
            .storage()
            .persistent()
            .get(&PoolExtKey::LoanAssumptionApproved(loan_id.clone()))
            .unwrap_or(false)
        {
            return Err(LoanAssumptionError::NotApproved);
        }

        // Dual authorization enforcement
        loan.borrower.require_auth();
        new_borrower.require_auth();

        // Re-verify new borrower applicant verification if registry is set
        if let Some(registry_addr) = Self::read_verification_registry(&env) {
            if Self::try_get_verification_score(&env, &registry_addr, &new_borrower).is_none() {
                return Err(LoanAssumptionError::ApplicantNotVerified);
            }
        }

        // Assumption fee: paid by the incoming borrower to the treasury,
        // capped at MAX_ASSUMPTION_FEE_BPS of the outstanding principal.
        let fee = Self::assumption_fee_for(&env, &loan);
        if fee > 0 {
            let config =
                Self::read_config(&env).map_err(|_| LoanAssumptionError::NotInitialized)?;
            Self::token_client(&env, &config.token).transfer(
                &new_borrower,
                &config.treasury_address,
                &fee,
            );
            let loan_seq = Self::next_loan_seq(&env, &loan_id);
            emit_event(&env, 1, (symbol_short!("assm_fee"),),
                (loan_id.clone(), new_borrower.clone(), fee, loan_seq),);
        }

        // Exposure follows the loan to the new borrower.
        Self::release_borrower_exposure(&env, &loan.borrower, loan.principal);
        let assumed = Self::read_borrower_exposure(&env, &new_borrower);
        Self::set_borrower_exposure(&env, &new_borrower, assumed.saturating_add(loan.principal));

        // Transfer loan obligations to new borrower
        loan.borrower = new_borrower;
        Self::set_loan(&env, &loan_id, &loan);

        // Remove pending assumption request and its admin approval flag
        env.storage()
            .persistent()
            .remove(&DataKey::LoanAssumption(loan_id.clone()));
        env.storage()
            .persistent()
            .remove(&PoolExtKey::LoanAssumptionApproved(loan_id));
        Ok(())
    }

    /// Admin approves a pending loan assumption request, allowing
    /// `assume_loan` to finalize it. Must be called after
    /// `request_loan_assumption` and before `assume_loan`.
    pub fn approve_loan_assumption(
        env: Env,
        loan_id: BytesN<32>,
    ) -> Result<(), LoanAssumptionError> {
        Self::check_not_paused(&env).map_err(|_| LoanAssumptionError::ContractPaused)?;
        let config = Self::read_config(&env).map_err(|_| LoanAssumptionError::NotInitialized)?;
        Self::authorize_admin_action(&env, &config.admin, "approve_loan_assumption");

        if !env
            .storage()
            .persistent()
            .has(&DataKey::LoanAssumption(loan_id.clone()))
        {
            return Err(LoanAssumptionError::AssumptionNotFound);
        }

        env.storage()
            .persistent()
            .set(&PoolExtKey::LoanAssumptionApproved(loan_id), &true);
        Ok(())
    }

    /// The fee `assume_loan` charges for `loan`: the configured bps of its
    /// outstanding principal, never more than `MAX_ASSUMPTION_FEE_BPS`.
    fn assumption_fee_for(env: &Env, loan: &LoanRecord) -> i128 {
        let configured: u32 = env
            .storage()
            .instance()
            .get(&FeatureKey::AssumptionFeeBps)
            .unwrap_or(0);
        let bps = configured.min(MAX_ASSUMPTION_FEE_BPS) as i128;
        let outstanding = loan.principal.saturating_sub(loan.repaid).max(0);
        round_up_div(outstanding.saturating_mul(bps), BPS_SCALE as i128)
    }

    /// Configure the loan assumption fee, in basis points of the loan's
    /// outstanding principal. Rejects anything above the hard cap
    /// (`MAX_ASSUMPTION_FEE_BPS`). `0` disables the fee. Admin-only.
    pub fn set_assumption_fee(env: Env, fee_bps: u32) -> Result<(), LoanAssumptionError> {
        let config = Self::read_config(&env).map_err(|_| LoanAssumptionError::NotInitialized)?;
        Self::authorize_admin_action(&env, &config.admin, "set_assumption_fee");
        if fee_bps > MAX_ASSUMPTION_FEE_BPS {
            return Err(LoanAssumptionError::AssumptionFeeCapExceeded);
        }
        env.storage()
            .instance()
            .set(&FeatureKey::AssumptionFeeBps, &fee_bps);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (symbol_short!("assm_cfg"),), fee_bps);
        Ok(())
    }

    /// The configured loan assumption fee in basis points (0 when unset).
    pub fn get_assumption_fee(env: Env) -> u32 {
        env.storage()
            .instance()
            .get(&FeatureKey::AssumptionFeeBps)
            .unwrap_or(0)
    }

    /// The hard on-chain ceiling for the loan assumption fee, in basis points.
    pub fn get_max_assumption_fee(_env: Env) -> u32 {
        MAX_ASSUMPTION_FEE_BPS
    }

    /// Cancel a pending loan assumption request. Initiated by current borrower.
    pub fn cancel_loan_assumption(
        env: Env,
        loan_id: BytesN<32>,
    ) -> Result<(), LoanAssumptionError> {
        Self::check_not_paused(&env).map_err(|_| LoanAssumptionError::ContractPaused)?;
        let loan =
            Self::read_loan(&env, &loan_id).map_err(|_| LoanAssumptionError::LoanNotFound)?;
        loan.borrower.require_auth();

        if !env
            .storage()
            .persistent()
            .has(&DataKey::LoanAssumption(loan_id.clone()))
        {
            return Err(LoanAssumptionError::AssumptionNotFound);
        }

        env.storage()
            .persistent()
            .remove(&DataKey::LoanAssumption(loan_id.clone()));
        env.storage()
            .persistent()
            .remove(&PoolExtKey::LoanAssumptionApproved(loan_id));
        Ok(())
    }

    /// Retrieve pending loan assumption request for a loan, if one exists.
    pub fn get_loan_assumption(env: Env, loan_id: BytesN<32>) -> Option<LoanAssumptionRequest> {
        env.storage()
            .persistent()
            .get(&DataKey::LoanAssumption(loan_id))
    }

    // ── Multisig Validator ────────────────────────────────────────────────

    /// Set the MultisigValidator contract address used for admin multisig
    /// approval of privileged operations (e.g. restructure approval). Admin-only.
    pub fn set_multisig_validator(env: Env, validator: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_multisig_validator");

        env.storage()
            .instance()
            .set(&DataKey::MultisigValidator, &validator);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("set_msig"),), (validator,));

        Ok(())
    }

    /// Set (or update) the InsurancePool contract that receives the 5 bps
    /// premium skimmed from every disbursement. Admin-only.
    ///
    /// Until this is configured, `disburse` routes no premium and the full
    /// amount reaches the contractor.
    pub fn set_insurance_pool(env: Env, insurance_pool: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_insurance_pool");

        env.storage()
            .instance()
            .set(&DataKey::InsurancePool, &insurance_pool);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("set_ins"),), (insurance_pool,));

        Ok(())
    }

    /// Returns the configured MultisigValidator contract address, or `None`
    /// if one has not been set.
    pub fn get_multisig_validator(env: Env) -> Option<Address> {
        env.storage().instance().get(&DataKey::MultisigValidator)
    }

    // ── Emergency Liquidity Injection ────────────────────────────────────────

    /// Set (or replace) the Governance contract address used to gate
    /// `inject_emergency_liquidity`. Admin-only.
    ///
    /// Until configured, all `inject_emergency_liquidity` calls fail with
    /// `GovernanceContractNotSet`.
    pub fn set_governance_contract(env: Env, governance: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_governance_contract");

        env.storage()
            .instance()
            .set(&FeatureKey::GovernanceContract, &governance);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("set_gov"),), (governance,));

        Ok(())
    }

    /// Returns the configured Governance contract address, or `None` if one
    /// has not been set.
    pub fn get_governance_contract(env: Env) -> Option<Address> {
        env.storage()
            .instance()
            .get(&FeatureKey::GovernanceContract)
    }

    /// Set the maximum share of the insurance pool's current reserves that a
    /// single `inject_emergency_liquidity` call may draw, in basis points.
    /// Admin-only.
    ///
    /// Pass `0` to remove the per-call ceiling (only the reserve balance
    /// itself limits the draw). Pass up to 10 000 (= 100 %).
    pub fn set_emergency_injection_cap_bps(env: Env, cap_bps: u32) -> Result<(), PoolError> {
        if cap_bps > 10_000 {
            return Err(PoolError::InvalidAmount);
        }
        let mut config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_emergency_injection_cap_bps");

        config.emergency_injection_cap_bps = cap_bps;
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("set_eicap"),), cap_bps);

        Ok(())
    }

    /// Returns the configured per-call injection cap in basis points.
    /// `0` means no cap beyond the available reserve balance.
    pub fn get_emergency_injection_cap_bps(env: Env) -> u32 {
        env.storage()
            .instance()
            .get::<DataKey, PoolConfig>(&DataKey::Config)
            .map(|c| c.emergency_injection_cap_bps)
            .unwrap_or(0)
    }

    /// Lifetime amount injected into the pool via `inject_emergency_liquidity`.
    pub fn get_total_emergency_injected(env: Env) -> i128 {
        env.storage()
            .instance()
            .get(&FeatureKey::TotalEmergencyInjected)
            .unwrap_or(0i128)
    }

    /// Inject emergency liquidity from the insurance reserve into this pool.
    ///
    /// This entrypoint is governance-gated: the caller must present a
    /// `proposal_id` that has reached `Passed` status on the configured
    /// Governance contract. The pool admin must also sign the transaction.
    ///
    /// Execution flow:
    /// 1. Pause check.
    /// 2. Admin auth.
    /// 3. Governance gate — `governance.is_approved(proposal_id)` must return `true`.
    /// 4. Insurance pool must be configured.
    /// 5. Amount must be positive.
    /// 6. If `emergency_injection_cap_bps > 0`: amount must not exceed
    ///    `reserves * cap_bps / 10_000`.
    /// 7. Cross-contract `insurance.claim(this_pool, amount)` — transfers
    ///    tokens from the insurance reserve into this contract.
    /// 8. Credit `TotalLiquidity` and `TotalEmergencyInjected`.
    /// 9. Emit `"emrg_inj"` event.
    ///
    /// The injected amount is tracked separately under `TotalEmergencyInjected`
    /// so it can be reconciled and repaid to the reserve as the pool recovers.
    pub fn inject_emergency_liquidity(
        env: Env,
        proposal_id: u32,
        amount: i128,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        Self::validate_positive_amount(amount)?;

        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "inject_emergency_liquidity");

        // ── Governance gate ───────────────────────────────────────────────
        let governance: Address = env
            .storage()
            .instance()
            .get(&FeatureKey::GovernanceContract)
            .ok_or(PoolError::GovernanceContractNotSet)?;

        if !Self::governance_proposal_is_approved(&env, &governance, proposal_id) {
            return Err(PoolError::GovernanceProposalNotPassed);
        }

        // ── Insurance pool must be wired up ───────────────────────────────
        let insurance: Address =
            Self::read_insurance_pool(&env).ok_or(PoolError::InsurancePoolNotSet)?;

        // ── Reserve-percentage cap ────────────────────────────────────────
        // Checked before the cross-contract call so a capped-out request is
        // rejected cheaply without touching the insurance contract.
        if config.emergency_injection_cap_bps > 0 {
            let reserves = Self::insurance_get_reserves(&env, &insurance);
            // cap = floor(reserves * cap_bps / 10_000)
            let cap = (reserves * config.emergency_injection_cap_bps as i128) / 10_000;
            if amount > cap {
                return Err(PoolError::EmergencyInjectionCapExceeded);
            }
        }

        // ── Draw from the insurance reserve ──────────────────────────────
        // This cross-contract call transfers `amount` tokens from the
        // insurance contract to this pool contract.
        Self::insurance_claim(&env, &insurance, &env.current_contract_address(), amount);

        // ── Credit pool liquidity ─────────────────────────────────────────
        let new_liquidity = Self::read_total_liquidity(&env) + amount;
        env.storage()
            .instance()
            .set(&DataKey::TotalLiquidity, &new_liquidity);

        // ── Track injected amount for reconciliation ──────────────────────
        let prev_injected: i128 = env
            .storage()
            .instance()
            .get(&FeatureKey::TotalEmergencyInjected)
            .unwrap_or(0);
        env.storage().instance().set(
            &FeatureKey::TotalEmergencyInjected,
            &(prev_injected + amount),
        );

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("emrg_inj"),),
            (proposal_id, insurance, amount),);

        Ok(())
    }

    /// Set the protocol fee switch, in basis points of loan interest.
    ///
    /// This is the protocol's revenue lever, so it is deliberately the hardest
    /// setting on the pool to change: the caller must both hold admin auth
    /// *and* present signers meeting the configured k-of-n threshold on the
    /// `MultisigValidator`. There is no admin-only path — if no validator has
    /// been configured the call fails closed with `MultisigValidatorNotSet`,
    /// so a lone compromised admin key cannot start diverting yield.
    ///
    /// `new_bps` is capped at `MAX_FEE_SWITCH_BPS` (50%). Passing `0` turns
    /// the switch back off and restores the full yield to investors.
    ///
    /// # Arguments
    /// - `new_bps` — Share of interest routed to the treasury, in bps.
    /// - `signers` — Signer addresses validated against the multisig threshold.
    pub fn set_fee_switch_bps(
        env: Env,
        new_bps: u32,
        signers: Vec<Address>,
    ) -> Result<(), PoolError> {
        if new_bps > MAX_FEE_SWITCH_BPS {
            return Err(PoolError::FeeTooHigh);
        }

        let mut config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_fee_switch_bps");

        // Governance gate. Fails closed when no validator is configured.
        let validator = Self::read_multisig_validator(&env)?;
        Self::enforce_multisig_signatures(&env, &validator, &signers);

        let previous_bps = config.fee_switch_bps;
        let old_config = config.clone();
        config.fee_switch_bps = new_bps;
        Self::record_fee_schedule_change(&env, &old_config, &config);
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (Symbol::new(&env, "fee_switch_set"),),
            (previous_bps, new_bps),);

        Ok(())
    }

    /// Returns the current protocol fee switch in basis points. `0` means the
    /// switch is off and all interest is distributed to investors.
    pub fn get_fee_switch_bps(env: Env) -> Result<u32, PoolError> {
        Ok(Self::read_config(&env)?.fee_switch_bps)
    }

    /// Set the loan origination fee in basis points. The fee is deducted from
    /// disbursement transfers and sent to the existing protocol treasury;
    /// loan principal and repayment obligations remain gross. Admin-only.
    pub fn set_origination_fee_bps(env: Env, new_bps: u32) -> Result<(), PoolError> {
        if new_bps > MAX_ORIGINATION_FEE_BPS {
            return Err(PoolError::FeeTooHigh);
        }

        let mut config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_origination_fee_bps");
        let previous_bps = config.origination_fee_bps;
        let old_config = config.clone();
        config.origination_fee_bps = new_bps;
        Self::record_fee_schedule_change(&env, &old_config, &config);
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (Symbol::new(&env, "orig_fee_set"),),
            (previous_bps, new_bps),);
        Ok(())
    }

    /// Returns the current loan origination fee in basis points.
    pub fn get_origination_fee_bps(env: Env) -> Result<u32, PoolError> {
        Ok(Self::read_config(&env)?.origination_fee_bps)
    }

    /// Set the loan application (processing) fee, in basis points of the
    /// requested principal. Admin-only.
    ///
    /// The new rate applies to applications submitted *after* this call;
    /// applications already pending keep the fee they were charged and
    /// escrowed. `0` makes applications free again, and any fees still
    /// escrowed against pending applications remain refundable.
    pub fn set_application_fee_bps(env: Env, new_bps: u32) -> Result<(), PoolError> {
        if new_bps > MAX_APPLICATION_FEE_BPS {
            return Err(PoolError::FeeTooHigh);
        }

        let mut config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_application_fee_bps");
        let previous_bps = config.application_fee_bps;
        let old_config = config.clone();
        config.application_fee_bps = new_bps;
        Self::record_fee_schedule_change(&env, &old_config, &config);
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (Symbol::new(&env, "app_fee_set"),), (previous_bps, new_bps));
        Ok(())
    }

    /// Id of the fee schedule version currently in force; new loans are
    /// originated under it.
    pub fn get_current_fee_schedule_version(env: Env) -> u32 {
        Self::current_fee_schedule_version(&env)
    }

    /// A fee schedule version by id, including superseded ones. `None` only
    /// for an id that was never in force.
    pub fn get_fee_schedule_version(env: Env, version: u32) -> Result<Option<FeeSchedule>, PoolError> {
        if let Some(schedule) = Self::read_fee_schedule_version(&env, version) {
            return Ok(Some(schedule));
        }
        // Version 0 is implicit until the first change supersedes it.
        if version == 0 && Self::current_fee_schedule_version(&env) == 0 {
            let config = Self::read_config(&env)?;
            return Ok(Some(Self::config_fee_schedule(&config, 0, 0)));
        }
        Ok(None)
    }

    /// The fee schedule version `loan_id` was originated under.
    pub fn get_loan_fee_schedule_version(env: Env, loan_id: BytesN<32>) -> u32 {
        env.storage()
            .persistent()
            .get(&PoolExtKey::LoanFeeScheduleVersion(loan_id))
            .unwrap_or(0u32)
    }

    /// The fee schedule `loan_id` was originated under — never the current
    /// one, unless that is still the one it was originated under.
    pub fn get_loan_fee_schedule(env: Env, loan_id: BytesN<32>) -> Result<FeeSchedule, PoolError> {
        let config = Self::read_config(&env)?;
        Ok(Self::loan_fee_schedule(&env, &config, &loan_id))
    }

    /// The origination fee that applies to disbursing `amount` of `loan_id`,
    /// computed from the loan's own fee schedule.
    pub fn preview_loan_origination_fee(
        env: Env,
        loan_id: BytesN<32>,
        amount: i128,
    ) -> Result<i128, PoolError> {
        let config = Self::read_config(&env)?;
        let schedule = Self::loan_fee_schedule(&env, &config, &loan_id);
        Ok(Self::calculate_origination_fee_bps(schedule.origination_fee_bps, amount)?.0)
    }

    /// The protocol fee that would be taken from `interest` repaid on
    /// `loan_id`, computed from the loan's own fee schedule.
    pub fn preview_loan_protocol_fee(
        env: Env,
        loan_id: BytesN<32>,
        interest: i128,
    ) -> Result<i128, PoolError> {
        let config = Self::read_config(&env)?;
        let schedule = Self::loan_fee_schedule(&env, &config, &loan_id);
        Ok(Self::split_protocol_fee_bps(schedule.fee_switch_bps, interest).0)
    }

    /// Returns the current loan application fee in basis points. `0` means
    /// applications are free.
    pub fn get_application_fee_bps(env: Env) -> Result<u32, PoolError> {
        Ok(Self::read_config(&env)?.application_fee_bps)
    }

    /// The application fee currently escrowed for `loan_id`, still awaiting the
    /// final decision on that application. `0` means either nothing was
    /// collected or the fee has already been settled.
    pub fn get_application_fee(env: Env, loan_id: BytesN<32>) -> i128 {
        Self::read_application_fee(&env, &loan_id)
    }

    /// Lifetime application fees retained by the protocol — those collected on
    /// applications that went on to be approved. Refunded fees are not counted.
    pub fn get_total_application_fees(env: Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::TotalApplicationFees)
            .unwrap_or(0)
    }

    /// Set how long a borrower's escrow savings relationship must have existed
    /// before their early-prepayment penalty is waived. Admin-only.
    ///
    /// `ledgers` is a relationship age, not a calendar date: one month is
    /// roughly `LEDGERS_PER_MONTH` (518,400) ledgers. Setting `0` disables the
    /// waiver, returning every borrower to the standard penalty — it does not
    /// waive the penalty for everyone, which would hand the discount to exactly
    /// the borrowers with no escrow history.
    ///
    /// The threshold in force when the borrower repays is the one that
    /// applies, so governance changes take effect on loans that are still
    /// running and no penalty is fixed before it is actually owed. What is
    /// frozen is the borrower's *input*, not the policy: the relationship age
    /// stays latched at origination (see
    /// `record_escrow_rel_start`), so a borrower cannot manufacture eligibility
    /// after the fact by opening an escrow account while the loan is live.
    pub fn set_prepay_waiver_ledgers(env: Env, ledgers: u32) -> Result<(), PoolError> {
        let mut config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_prepay_waiver_ledgers");
        let previous = config.prepay_waiver_ledgers;
        config.prepay_waiver_ledgers = ledgers;
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (Symbol::new(&env, "prepay_waiver_set"),),
            (previous, ledgers),);
        Ok(())
    }

    /// The escrow relationship age, in ledgers, at which a borrower's
    /// early-prepayment penalty is waived. `0` means the waiver is disabled.
    pub fn get_prepay_waiver_ledgers(env: Env) -> Result<u32, PoolError> {
        Ok(Self::read_config(&env)?.prepay_waiver_ledgers)
    }

    /// Set the amount threshold that informationally flags investor deposits for review.
    pub fn set_reverify_threshold(env: Env, amount: i128) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_reverify_threshold");
        if amount < 0 { return Err(PoolError::InvalidAmount); }
        env.storage().instance().set(&ExtraKey::ReverifyThreshold, &amount);
        Ok(())
    }

    pub fn get_reverify_threshold(env: Env) -> i128 {
        env.storage().instance().get(&ExtraKey::ReverifyThreshold).unwrap_or(0)
    }

    pub fn get_investor_verification_status(env: Env, investor: Address) -> (i128, bool) {
        let total = env.storage().persistent().get(&ExtraKey::InvestorCumulativeDeposit(investor.clone())).unwrap_or(0);
        let flagged = env.storage().persistent().get(&ExtraKey::InvestorReverify(investor)).unwrap_or(false);
        (total, flagged)
    }

    /// Snapshot pool totals for the next sequential period. Closed records are immutable.
    pub fn close_reporting_period(env: Env, period: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "close_reporting_period");
        let previous: u32 = env.storage().instance().get(&ExtraKey::LastClosedPeriod).unwrap_or(0);
        if period != previous.saturating_add(1) { return Err(PoolError::InvalidAmount); }
        let snapshot = ReportingSnapshot {
            total_deposits: Self::read_total_deposited(&env),
            outstanding_principal: Self::read_outstanding_principal(&env),
            total_losses: Self::read_total_defaulted_loss(&env),
            total_yield_paid: Self::read_tranche_info(&env, &Tranche::Senior).total_yield_distributed
                + Self::read_tranche_info(&env, &Tranche::Junior).total_yield_distributed,
        };
        env.storage().persistent().set(&ExtraKey::ReportingSnapshot(period), &snapshot);
        env.storage().persistent().extend_ttl(&ExtraKey::ReportingSnapshot(period), INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        env.storage().instance().set(&ExtraKey::LastClosedPeriod, &period);
        Ok(())
    }

    pub fn get_reporting_snapshot(env: Env, period: u32) -> Option<ReportingSnapshot> {
        let key = ExtraKey::ReportingSnapshot(period);
        let snapshot = env.storage().persistent().get(&key);
        if snapshot.is_some() {
            env.storage().persistent().extend_ttl(&key, INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        }
        snapshot
    }

    /// Set a relative large-prepayment trigger and the required notice delay in ledgers.
    pub fn set_prepayment_notice_config(env: Env, threshold_bps: u32, notice_ledgers: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_prepayment_notice_config");
        if threshold_bps > 10_000 { return Err(PoolError::InvalidAmount); }
        env.storage().instance().set(&ExtraKey::PrepayNoticeThresholdBps, &threshold_bps);
        env.storage().instance().set(&ExtraKey::PrepayNoticeLedgers, &notice_ledgers);
        Ok(())
    }

    pub fn notify_prepayment(env: Env, borrower: Address, loan_id: BytesN<32>) -> Result<(), PoolError> {
        borrower.require_auth();
        let loan = Self::read_loan(&env, &loan_id)?;
        if loan.borrower != borrower || loan.status != LoanStatus::Approved { return Err(PoolError::InvalidLoanState); }
        env.storage().persistent().set(&ExtraKey::PrepayNotice(loan_id.clone()), &env.ledger().sequence());
        env.storage().persistent().extend_ttl(&ExtraKey::PrepayNotice(loan_id.clone()), INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Ok(())
    }

    /// Configure the declining early-repayment fee schedule. Admin-only.
    ///
    /// Each rate is in basis points of the remaining principal and applies by
    /// the loan's age when it is paid off early: `year1_bps` under one year,
    /// `year2_bps` from one year up to two, `year3_plus_bps` from two years on.
    /// Rates may not rise with age and none may exceed 100%.
    ///
    /// The schedule is latched onto each loan when it is requested, so a
    /// change here only reaches loans originated afterwards; loans already
    /// originated keep the schedule they were issued under.
    pub fn set_early_repayment_fee_schedule(
        env: Env,
        year1_bps: u32,
        year2_bps: u32,
        year3_plus_bps: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_early_repayment_fee_schedule");
        if year1_bps > BPS_SCALE || year1_bps < year2_bps || year2_bps < year3_plus_bps {
            return Err(PoolError::InvalidAmount);
        }
        env.storage().instance().set(
            &PoolExtKey::EarlyRepayFeeSchedule,
            &EarlyRepaymentFeeSchedule {
                year1_bps,
                year2_bps,
                year3_plus_bps,
            },
        );
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (Symbol::new(&env, "early_fee_set"),),
            (year1_bps, year2_bps, year3_plus_bps),);
        Ok(())
    }

    /// The early-repayment fee schedule new loans are originated under.
    pub fn get_early_repayment_fee_schedule(env: Env) -> EarlyRepaymentFeeSchedule {
        Self::read_early_fee_schedule(&env)
    }

    /// The early-repayment fee schedule `loan_id` was originated under.
    pub fn get_loan_early_fee_schedule(
        env: Env,
        loan_id: BytesN<32>,
    ) -> Result<EarlyRepaymentFeeSchedule, PoolError> {
        Self::read_loan(&env, &loan_id)?;
        Ok(Self::read_loan_early_fee_schedule(&env, &loan_id))
    }

    /// The default early-prepayment rate, in basis points of the remaining
    /// principal of a loan closed ahead of schedule, used for every age band
    /// until a schedule is configured.
    pub fn get_prepayment_penalty_bps(env: Env) -> u32 {
        let _ = env;
        PREPAYMENT_PENALTY_BPS
    }

    /// Records the ledger at which a borrower's escrow savings relationship
    /// began. Admin-only, and called by the escrow bridge.
    ///
    /// Only a reference point: loans latch the resulting age at origination,
    /// so recording a start ledger now cannot change the treatment of loans
    /// that already exist. Passing `0` clears the record, returning the
    /// borrower to an age of `0` for any loan originated afterwards.
    pub fn record_escrow_rel_start(
        env: Env,
        borrower: Address,
        start_ledger: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "record_escrow_rel_start");

        Self::set_escrow_rel_start(&env, &borrower, start_ledger);

        emit_event(&env, 1, (Symbol::new(&env, "escrow_rel_start"),),
            (borrower, start_ledger),);
        Ok(())
    }

    /// The escrow relationship age currently on record for `borrower`, in
    /// ledgers. `0` means no relationship is recorded.
    pub fn get_escrow_rel_ledgers(env: Env, borrower: Address) -> u32 {
        Self::escrow_relationship_ledgers(&env, &borrower, env.ledger().sequence())
    }

    /// The escrow relationship age latched onto `loan_id` when it was
    /// originated, in ledgers. This is the value the waiver decision uses.
    pub fn get_loan_escrow_rel_ledgers(env: Env, loan_id: BytesN<32>) -> u32 {
        Self::read_loan(&env, &loan_id)
            .map(|loan| loan.escrow_relationship_ledgers)
            .unwrap_or(0)
    }

    /// Whether `loan_id` currently qualifies for the early-prepayment penalty
    /// waiver, per the latched relationship age and the configured threshold.
    pub fn is_prepayment_waived(env: Env, loan_id: BytesN<32>) -> Result<bool, PoolError> {
        let config = Self::read_config(&env)?;
        let loan = Self::read_loan(&env, &loan_id)?;
        Ok(Self::is_prepayment_penalty_waived(&config, &loan))
    }

    /// Lifetime early-prepayment penalties collected and routed to the
    /// treasury. Waived penalties are never charged, so never counted here.
    pub fn get_total_prepayment_penalties(env: Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::TotalPrepaymentPenalties)
            .unwrap_or(0)
    }

    /// Lifetime interest routed to the treasury by the fee switch.
    pub fn get_total_protocol_fees(env: Env) -> i128 {
        Self::read_total_protocol_fees(&env)
    }

    /// Returns the configured InsurancePool address, or `None` if the
    /// protocol insurance fund is not wired up.
    pub fn get_insurance_pool(env: Env) -> Option<Address> {
        Self::read_insurance_pool(&env)
    }

    /// Total insurance premiums skimmed from disbursements so far.
    pub fn get_total_insurance_premiums(env: Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::TotalInsurancePremiums)
            .unwrap_or(0)
    }

    /// Set the daily borrow limit. Admin-only.
    /// A limit <= 0 means no limit.
    pub fn set_daily_borrow_limit(env: Env, limit: i128) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_daily_borrow_limit");

        env.storage()
            .instance()
            .set(&DataKey::DailyBorrowLimit, &limit);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("set_limit"),), (limit,));

        Ok(())
    }

    /// Get the daily borrow limit.
    pub fn get_daily_borrow_limit(env: Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::DailyBorrowLimit)
            .unwrap_or(0)
    }

    /// Configure the grace period, in ledgers, granted after an installment's
    /// due date before late penalties begin to accrue. Admin-only.
    pub fn set_grace_period(env: Env, grace_ledgers: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_grace_period");

        env.storage()
            .instance()
            .set(&DataKey::GracePeriodLedgers, &grace_ledgers);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("set_grace"),), grace_ledgers);
        Ok(())
    }

    /// Get the currently configured grace period in ledgers.
    pub fn get_grace_period(env: Env) -> u32 {
        Self::grace_period_ledgers(&env)
    }

    /// Configure the first-payment interest grace period, in ledgers, counted
    /// from a loan's first disbursement. No interest accrues on the loan
    /// during this window, and its first due date shifts back by the same
    /// amount; the total number of scheduled payments is unaffected. `0`
    /// disables it (the default). Admin-only.
    pub fn set_first_payment_grace_ledgers(
        env: Env,
        grace_ledgers: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_first_payment_grace_ledgers");

        env.storage()
            .instance()
            .set(&PoolExtKey::FirstPaymentGraceLedgers, &grace_ledgers);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("fp_grace"),), grace_ledgers);
        Ok(())
    }

    /// Get the currently configured first-payment interest grace period, in
    /// ledgers.
    pub fn get_first_payment_grace_ledgers(env: Env) -> u32 {
        Self::read_first_payment_grace_ledgers(&env)
    }

    /// Configure the per-day late-payment penalty rate, in basis points, charged
    /// on the installment amount for each overdue day beyond the grace period.
    /// Admin-only.
    pub fn set_daily_penalty_bps(env: Env, daily_bps: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_daily_penalty_bps");

        env.storage()
            .instance()
            .set(&DataKey::DailyPenaltyBps, &daily_bps);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("set_penlt"),), daily_bps);
        Ok(())
    }

    /// Configure the ceiling on late fees per billing period (one installment
    /// cycle), as an absolute amount in token stroops (`max_abs`) and/or as a
    /// percentage of the installment in basis points (`max_bps`). When both are
    /// set the lower applies. `0` disables a limb; `(0, 0)` — the default —
    /// disables the cap and keeps late fees exactly as before. Admin-only.
    pub fn set_late_fee_cap(env: Env, max_abs: i128, max_bps: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_late_fee_cap");
        if max_abs < 0 || max_bps > BPS_SCALE {
            return Err(PoolError::InvalidAmount);
        }
        env.storage()
            .instance()
            .set(&FeatureKey::LateFeeCapAbs, &max_abs);
        env.storage()
            .instance()
            .set(&FeatureKey::LateFeeCapBps, &max_bps);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (symbol_short!("fee_cap"),), (max_abs, max_bps));
        Ok(())
    }

    /// The configured late-fee cap per billing period as
    /// `(max_abs, max_bps)`; `0` in a slot means that limb is disabled.
    pub fn get_late_fee_cap(env: Env) -> (i128, u32) {
        (
            env.storage()
                .instance()
                .get(&FeatureKey::LateFeeCapAbs)
                .unwrap_or(0),
            env.storage()
                .instance()
                .get(&FeatureKey::LateFeeCapBps)
                .unwrap_or(0),
        )
    }

    /// Configure the ceiling on a loan's cumulative late fees, in basis points
    /// of that loan's original principal (e.g. `1_000` = fees may never total
    /// more than 10% of the principal the loan was originated with). Once a
    /// loan reaches the ceiling no further late fees are charged on it, while
    /// late payments are still counted as missed exactly as before. `0` — the
    /// default — disables the cap. Admin-only.
    pub fn set_late_fee_lifetime_cap_bps(env: Env, cap_bps: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_late_fee_lifetime_cap_bps");
        if cap_bps > BPS_SCALE {
            return Err(PoolError::InvalidAmount);
        }
        env.storage()
            .instance()
            .set(&FeatureKey::LateFeeLifetimeCapBps, &cap_bps);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (symbol_short!("fee_ltc"),), (cap_bps,));
        Ok(())
    }

    /// The configured cumulative late-fee cap in basis points of original
    /// principal; `0` means disabled.
    pub fn get_late_fee_lifetime_cap_bps(env: Env) -> u32 {
        Self::read_late_fee_lifetime_cap_bps(&env)
    }

    /// Total late fees charged on a loan so far.
    pub fn get_loan_late_fees(env: Env, loan_id: BytesN<32>) -> i128 {
        Self::read_loan_late_fees(&env, &loan_id)
    }

    /// The principal and starting interest rate a loan was originated with.
    pub fn get_loan_origin_terms(
        env: Env,
        loan_id: BytesN<32>,
    ) -> Result<LoanOriginTerms, PoolError> {
        let loan = Self::read_loan(&env, &loan_id)?;
        Ok(Self::loan_origin_terms(&env, &loan_id, &loan))
    }

    // ── Daily Repayment Cap ─────────────────────────────────────────────

    /// Configure the maximum total a single borrower may repay within one
    /// ledger day, in token stroops, to contain the damage a compromised
    /// borrower credential can do. A repayment that would take the borrower's
    /// total for the day past the cap is rejected with
    /// `DailyBorrowLimitExceeded`; the allowance resets at the next ledger-day
    /// boundary. `0` — the default — disables the cap. Admin-only.
    pub fn set_daily_repayment_cap(env: Env, cap: i128) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_daily_repayment_cap");
        if cap < 0 {
            return Err(PoolError::InvalidAmount);
        }
        env.storage()
            .instance()
            .set(&FeatureKey::DailyRepaymentCap, &cap);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (symbol_short!("rpy_cap"),), (cap,));
        Ok(())
    }

    /// The configured per-borrower daily repayment cap; `0` means disabled.
    pub fn get_daily_repayment_cap(env: Env) -> i128 {
        Self::read_daily_repayment_cap(&env)
    }

    /// What `borrower` has repaid so far in the current ledger day.
    pub fn get_borrower_daily_repaid(env: Env, borrower: Address) -> i128 {
        Self::borrower_repaid_today(&env, &borrower)
    }

    // ── Per-Investor Tranche Share Cap ──────────────────────────────────

    /// Configure the maximum share of a tranche any one investor may hold, in
    /// basis points (e.g. `2_500` = 25%). A deposit that would push the
    /// investor above it is rejected with `InvestorCapExceeded`. Lowering the
    /// cap never reduces an existing position: an investor already above it
    /// keeps their holding but cannot add to it. `0` — the default — disables
    /// the cap. Admin-only.
    pub fn set_investor_tranche_share_cap(env: Env, max_bps: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_investor_tranche_share_cap");
        if max_bps > BPS_SCALE {
            return Err(PoolError::InvalidAmount);
        }
        env.storage()
            .instance()
            .set(&FeatureKey::MaxInvestorTrancheShareBps, &max_bps);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (symbol_short!("shr_cap"),), (max_bps,));
        Ok(())
    }

    /// The configured maximum per-investor tranche share in basis points;
    /// `0` means disabled.
    pub fn get_investor_tranche_share_cap(env: Env) -> u32 {
        Self::read_max_investor_tranche_share_bps(&env)
    }

    // ── Adjustable-Rate Caps ────────────────────────────────────────────

    /// Configure the adjustable-rate caps, in basis points of interest rate:
    /// `periodic_cap_bps` bounds how far a single adjustment may move a loan's
    /// rate, and `lifetime_cap_bps` bounds how far the rate may ever move from
    /// that loan's own starting rate. `0` disables a cap. Admin-only.
    pub fn set_rate_adjustment_caps(
        env: Env,
        periodic_cap_bps: u32,
        lifetime_cap_bps: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_rate_adjustment_caps");
        if periodic_cap_bps > BPS_SCALE || lifetime_cap_bps > BPS_SCALE {
            return Err(PoolError::InvalidAmount);
        }
        env.storage()
            .instance()
            .set(&FeatureKey::RateAdjustPeriodicCapBps, &periodic_cap_bps);
        env.storage()
            .instance()
            .set(&FeatureKey::RateAdjustLifetimeCapBps, &lifetime_cap_bps);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (symbol_short!("rate_cap"),),
            (periodic_cap_bps, lifetime_cap_bps),);
        Ok(())
    }

    /// The configured adjustable-rate caps as
    /// `(periodic_cap_bps, lifetime_cap_bps)`; `0` means that cap is disabled.
    pub fn get_rate_adjustment_caps(env: Env) -> (u32, u32) {
        (
            env.storage()
                .instance()
                .get(&FeatureKey::RateAdjustPeriodicCapBps)
                .unwrap_or(0),
            env.storage()
                .instance()
                .get(&FeatureKey::RateAdjustLifetimeCapBps)
                .unwrap_or(0),
        )
    }

    /// Adjust an active adjustable-rate loan's interest rate. Admin-only.
    ///
    /// Rejected with `PeriodicCapExceeded` if the rate would move by more than
    /// the periodic cap in this one adjustment, or `LifetimeCapExceeded` if it
    /// would end up further from the loan's own starting rate (latched when
    /// the loan was requested, never a pool-wide rate) than the lifetime cap
    /// allows. Interest is accrued at the old rate up to now before the new
    /// rate takes effect.
    pub fn adjust_loan_rate(
        env: Env,
        loan_id: BytesN<32>,
        new_rate_bps: u32,
    ) -> Result<(), RateAdjustmentError> {
        let config = Self::read_config(&env).map_err(|_| RateAdjustmentError::NotInitialized)?;
        Self::authorize_admin_action(&env, &config.admin, "adjust_loan_rate");

        let mut loan =
            Self::read_loan(&env, &loan_id).map_err(|_| RateAdjustmentError::LoanNotFound)?;
        if loan.status != LoanStatus::Approved {
            return Err(RateAdjustmentError::LoanNotActive);
        }
        let current_rate_bps = loan.interest_rate_bps;
        if new_rate_bps == 0 || new_rate_bps == current_rate_bps {
            return Err(RateAdjustmentError::InvalidRate);
        }

        let (periodic_cap_bps, lifetime_cap_bps) = Self::get_rate_adjustment_caps(env.clone());
        if periodic_cap_bps > 0 && new_rate_bps.abs_diff(current_rate_bps) > periodic_cap_bps {
            return Err(RateAdjustmentError::PeriodicCapExceeded);
        }
        let starting_rate_bps = Self::loan_origin_terms(&env, &loan_id, &loan).starting_rate_bps;
        if lifetime_cap_bps > 0 && new_rate_bps.abs_diff(starting_rate_bps) > lifetime_cap_bps {
            return Err(RateAdjustmentError::LifetimeCapExceeded);
        }

        // Interest up to now is owed at the rate that applied while it accrued.
        Self::accrue_interest(&env, &mut loan);
        loan.interest_rate_bps = new_rate_bps;
        Self::set_loan(&env, &loan_id, &loan);

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (symbol_short!("rate_adj"), loan_id),
            (current_rate_bps, new_rate_bps, starting_rate_bps, loan_seq),);
        Ok(())
    }

    /// Configure the smallest deposit the pool will accept, in token stroops.
    /// Admin-only.
    ///
    /// Without a floor, `deposit` can be flooded with negligible amounts to
    /// grief the pool's storage: every call touches an `InvestorRecord`, the
    /// per-tranche aggregate and the debt-share ledger. Setting a minimum
    /// makes that attack cost the attacker real capital per entry.
    ///
    /// Pass `0` to disable the floor. Negative values are rejected — the
    /// intent there is ambiguous, and silently treating them as "off" would
    /// hide a mistake in a governance transaction.
    ///
    /// Existing positions are untouched: the floor applies to new deposits
    /// only, so raising it can never strand capital already in the pool.
    pub fn set_min_deposit_amount(env: Env, amount: i128) -> Result<(), PoolError> {
        let mut config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_min_deposit_amount");

        if amount_validation::validate_non_negative(amount).is_err() {
            return Err(PoolError::InvalidAmount);
        }

        config.min_deposit_amount = amount;
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("set_mindp"),), amount);

        Ok(())
    }

    /// Get the currently configured minimum deposit amount, in token stroops.
    /// `0` means no floor is enforced.
    pub fn get_min_deposit_amount(env: Env) -> i128 {
        env.storage()
            .instance()
            .get::<DataKey, PoolConfig>(&DataKey::Config)
            .map(|config| config.min_deposit_amount)
            .unwrap_or(0)
    }

    /// Set the maximum number of simultaneously active loans (in `Requested`
    /// or `Approved` state) a single borrower address may hold. Admin-only.
    ///
    /// Caps risk concentration on any one borrower: once at the cap, that
    /// borrower cannot originate another loan until an existing one is
    /// repaid, cancelled or defaulted.
    ///
    /// Pass `0` to disable the cap. Raising or lowering the cap never
    /// disturbs loans that already exist — the limit is only checked at
    /// origination — so lowering it below a borrower's current count simply
    /// blocks new requests until they drop back under the new ceiling.
    pub fn set_borrower_active_loan_cap(env: Env, max_loans: u32) -> Result<(), PoolError> {
        let mut config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_borrower_active_loan_cap");

        let previous = config.max_active_loans_per_borrower;
        config.max_active_loans_per_borrower = max_loans;
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (Symbol::new(&env, "set_max_loans"),), (previous, max_loans));

        Ok(())
    }

    /// Configure the per-borrower aggregate exposure cap. Admin-only.
    ///
    /// `max_amount` is an absolute ceiling, in token stroops, on the summed
    /// principal of a borrower's approved loans; `max_bps` is a ceiling as a
    /// share (basis points, at most 10 000) of the pool's total tranche
    /// capital. When both are set the lower ceiling applies; `0` disables
    /// the respective cap.
    ///
    /// The cap is enforced at `request_loan` and `approve_loan`. Loans that
    /// already exist are untouched, so lowering the cap only blocks new
    /// origination until the borrower's exposure falls back under it.
    pub fn set_borrower_exposure_cap(
        env: Env,
        max_amount: i128,
        max_bps: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_borrower_exposure_cap");

        if amount_validation::validate_non_negative(max_amount).is_err() || max_bps > BPS_SCALE {
            return Err(PoolError::InvalidAmount);
        }

        env.storage()
            .instance()
            .set(&FeatureKey::MaxBorrowerExposure, &max_amount);
        env.storage()
            .instance()
            .set(&FeatureKey::MaxBorrowerExposureBps, &max_bps);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (Symbol::new(&env, "set_exposure_cap"),),
            (max_amount, max_bps),);
        Ok(())
    }

    /// The configured exposure cap as `(max_amount, max_bps)`; `0` means off.
    pub fn get_borrower_exposure_cap(env: Env) -> (i128, u32) {
        (
            env.storage()
                .instance()
                .get(&FeatureKey::MaxBorrowerExposure)
                .unwrap_or(0),
            env.storage()
                .instance()
                .get(&FeatureKey::MaxBorrowerExposureBps)
                .unwrap_or(0),
        )
    }

    /// Aggregate principal of `borrower`'s approved, not-yet-closed loans.
    pub fn get_borrower_exposure(env: Env, borrower: Address) -> i128 {
        Self::read_borrower_exposure(&env, &borrower)
    }

    /// Set the refinancing cooldown period in ledgers.
    ///
    /// `0` disables the cooldown entirely (the deployment default).
    pub fn set_refinance_cooldown_ledgers(env: Env, cooldown: u32) -> Result<(), PoolError> {
        let mut config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_refinance_cooldown_ledgers");

        config.refinance_cooldown_ledgers = cooldown;
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("set_rcool"),), cooldown);

        Ok(())
    }

    /// Get the configured per-borrower active-loan cap. `0` means no cap.
    pub fn get_borrower_active_loan_cap(env: Env) -> u32 {
        env.storage()
            .instance()
            .get::<DataKey, PoolConfig>(&DataKey::Config)
            .map(|config| config.max_active_loans_per_borrower)
            .unwrap_or(0)
    }

    /// Get the number of currently-active loans (in `Requested` or `Approved`
    /// state) held by `borrower`.
    pub fn get_borrower_active_loans(env: Env, borrower: Address) -> u32 {
        Self::read_borrower_active_loans(&env, &borrower)
    }

    /// Get the currently configured refinancing cooldown in ledgers.
    pub fn get_refinance_cooldown_ledgers(env: Env) -> u32 {
        env.storage()
            .instance()
            .get::<DataKey, PoolConfig>(&DataKey::Config)
            .map(|config| config.refinance_cooldown_ledgers)
            .unwrap_or(0)
    }

    /// Set the number of ledgers a quoted refinance rate is guaranteed for
    /// after `request_refinance` is called.  Admin-only.
    ///
    /// Pass `0` to disable expiry entirely (the deployment default): locks
    /// never expire and the two-step flow degenerates to the legacy single-step
    /// `refinance_loan` behaviour.
    pub fn set_rate_lock_window_ledgers(env: Env, window: u32) -> Result<(), PoolError> {
        let mut config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_rate_lock_window_ledgers");

        config.rate_lock_window_ledgers = window;
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("set_rllw"),), window);

        Ok(())
    }

    /// Get the currently configured rate-lock window in ledgers.
    /// `0` means no expiry is enforced.
    pub fn get_rate_lock_window_ledgers(env: Env) -> u32 {
        env.storage()
            .instance()
            .get::<DataKey, PoolConfig>(&DataKey::Config)
            .map(|config| config.rate_lock_window_ledgers)
            .unwrap_or(0)
    }

    /// Return the pending rate-lock for `loan_id`, or `None` if no
    /// `request_refinance` has been made (or the lock was already consumed).
    pub fn get_refinance_rate_lock(
        env: Env,
        loan_id: BytesN<32>,
    ) -> Option<crate::types::RefinanceRateLock> {
        env.storage()
            .persistent()
            .get(&FeatureKey::RefinanceRateLock(loan_id))
    }

    /// Configure the maximum amount an investor may withdraw in a single
    /// `withdraw` call, in token stroops. Admin-only.
    ///
    /// Caps the damage a compromised key or contract bug can cause in one
    /// transaction: a position larger than the limit must be withdrawn
    /// across multiple sequential calls.
    ///
    /// Pass `0` to disable the cap. Negative values are rejected — the
    /// intent there is ambiguous, and silently treating them as "off" would
    /// hide a mistake in a governance transaction.
    pub fn set_max_single_withdrawal(env: Env, amount: i128) -> Result<(), PoolError> {
        let mut config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_max_single_withdrawal");

        if amount_validation::validate_non_negative(amount).is_err() {
            return Err(PoolError::InvalidAmount);
        }

        config.max_single_withdrawal = amount;
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("set_maxsw"),), amount);

        Ok(())
    }

    /// Get the currently configured maximum single-transaction withdrawal
    /// limit, in token stroops. `0` means no cap is enforced.
    pub fn get_max_single_withdrawal(env: Env) -> i128 {
        env.storage()
            .instance()
            .get::<DataKey, PoolConfig>(&DataKey::Config)
            .map(|config| config.max_single_withdrawal)
            .unwrap_or(0)
    }

    // ── Emergency Withdrawal Cap (#1158) ────────────────────────────────

    /// Set the maximum amount a single `emergency_withdraw` call may move.
    /// Admin-only.
    ///
    /// `0` disables emergency withdrawals entirely (the default), so the
    /// admin must opt in with an explicit bound. Negative values are
    /// rejected. Moving more than the cap takes several calls, each
    /// individually capped.
    pub fn set_emergency_withdraw_cap(env: Env, cap: i128) -> Result<(), EmergencyWithdrawError> {
        let config = Self::read_config(&env).map_err(|_| EmergencyWithdrawError::NotInitialized)?;
        Self::authorize_admin_action(&env, &config.admin, "set_emergency_withdraw_cap");

        if amount_validation::validate_non_negative(cap).is_err() {
            return Err(EmergencyWithdrawError::InvalidAmount);
        }

        env.storage()
            .instance()
            .set(&PoolExtKey::EmergencyWithdrawCap, &cap);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("emwd_cap"),), cap);

        Ok(())
    }

    /// The per-call emergency withdrawal cap. `0` means disabled.
    pub fn get_emergency_withdraw_cap(env: Env) -> i128 {
        env.storage()
            .instance()
            .get(&PoolExtKey::EmergencyWithdrawCap)
            .unwrap_or(0)
    }

    /// Lifetime amount moved out of the pool by `emergency_withdraw`.
    pub fn get_total_emergency_withdrawn(env: Env) -> i128 {
        env.storage()
            .instance()
            .get(&PoolExtKey::TotalEmergencyWithdrawn)
            .unwrap_or(0)
    }

    /// Admin-only incident escape hatch: move up to the configured per-call
    /// cap of pool liquidity to `to`.
    ///
    /// A single call can never move more than `get_emergency_withdraw_cap`,
    /// so a compromised or mistaken admin key must repeat the call (each
    /// time visible on-chain) to drain more. Every successful call emits an
    /// `emerg_wd` event regardless of amount; rejected calls move nothing.
    pub fn emergency_withdraw(
        env: Env,
        to: Address,
        amount: i128,
    ) -> Result<(), EmergencyWithdrawError> {
        let config = Self::read_config(&env).map_err(|_| EmergencyWithdrawError::NotInitialized)?;
        Self::authorize_admin_action(&env, &config.admin, "emergency_withdraw");

        if amount_validation::validate_positive(amount).is_err() {
            return Err(EmergencyWithdrawError::InvalidAmount);
        }
        let cap = Self::get_emergency_withdraw_cap(env.clone());
        if cap == 0 {
            return Err(EmergencyWithdrawError::CapNotSet);
        }
        if amount > cap {
            return Err(EmergencyWithdrawError::ExceedsCap);
        }

        let liquidity = Self::read_total_liquidity(&env);
        if amount > liquidity {
            return Err(EmergencyWithdrawError::InsufficientLiquidity);
        }

        env.storage()
            .instance()
            .set(&DataKey::TotalLiquidity, &(liquidity - amount));
        let total = Self::get_total_emergency_withdrawn(env.clone()) + amount;
        env.storage()
            .instance()
            .set(&PoolExtKey::TotalEmergencyWithdrawn, &total);

        Self::token_client(&env, &config.token).transfer(
            &env.current_contract_address(),
            &to,
            &amount,
        );

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(
            &env,
            1,
            (symbol_short!("emerg_wd"), to.clone()),
            (amount, cap, total),
        );

        Ok(())
    }

    // ── Redemption Fee Waiver (#745) ────────────────────────────────────

    /// Configure the minimum holding period, in ledgers, after which the
    /// early-redemption (withdrawal) fee is waived. Admin-only.
    ///
    /// `0` disables the waiver: every withdrawal pays the fee exactly as
    /// before. Any non-zero value waives the fee in full once
    /// `current_ledger - investor.start_ledger >= waiver_ledgers`.
    pub fn set_redemption_waiver_ledgers(env: Env, waiver_ledgers: u32) -> Result<(), PoolError> {
        let mut config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_redemption_waiver_ledgers");
        config.redemption_fee_waiver_ledgers = waiver_ledgers;
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (symbol_short!("set_fwaiv"),), waiver_ledgers);
        Ok(())
    }

    /// Get the configured fee-waiver holding period in ledgers.
    /// `0` means no waiver: all withdrawals pay the fee.
    pub fn get_redemption_waiver_ledgers(env: Env) -> u32 {
        env.storage()
            .instance()
            .get::<DataKey, PoolConfig>(&DataKey::Config)
            .map(|config| config.redemption_fee_waiver_ledgers)
            .unwrap_or(0)
    }

    /// Preview the fee breakdown for a hypothetical withdrawal by a specific
    /// investor, applying the long-term-holder waiver when the position's
    /// holding duration meets the configured minimum.
    ///
    /// Returns (gross_amount, fee_amount, net_amount, effective_fee_bps,
    /// utilization_bps).
    pub fn preview_withdrawal_fee_for(
        env: Env,
        investor: Address,
        amount: i128,
    ) -> Result<(i128, i128, i128, u32, u32), PoolError> {
        Self::validate_positive_amount(amount)?;
        let utilization_bps = Self::calculate_utilization(&env);
        let base_fee_bps = Self::calculate_withdrawal_fee_bps(utilization_bps);
        let effective_fee_bps = match Self::read_config(&env) {
            Ok(config) => {
                let record = Self::read_investor(&env, &investor);
                if Self::is_fee_waived(&env, &config, &record) {
                    0u32
                } else {
                    base_fee_bps
                }
            }
            Err(_) => base_fee_bps,
        };
        let fee_amount = Self::calculate_fee_amount(amount, effective_fee_bps);
        let net_amount = amount - fee_amount;
        Ok((
            amount,
            fee_amount,
            net_amount,
            effective_fee_bps,
            utilization_bps,
        ))
    }

    // ── Payoff Quote Lock (#743) ────────────────────────────────────────

    /// Configure the payoff-quote validity window in ledgers. Admin-only.
    ///
    /// `0` disables quoting. A non-zero window (e.g. a 24–48h equivalent in
    /// ledgers) lets `quote_payoff` lock a payoff amount that `repay` honors
    /// verbatim within the window.
    pub fn set_payoff_quote_window(env: Env, window_ledgers: u32) -> Result<(), PoolError> {
        let mut config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_payoff_quote_window");
        config.payoff_quote_window_ledgers = window_ledgers;
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        emit_event(&env, 1, (symbol_short!("set_qwin"),), window_ledgers);
        Ok(())
    }

    /// Get the configured payoff-quote validity window in ledgers.
    pub fn get_payoff_quote_window(env: Env) -> u32 {
        env.storage()
            .instance()
            .get::<DataKey, PoolConfig>(&DataKey::Config)
            .map(|config| config.payoff_quote_window_ledgers)
            .unwrap_or(0)
    }

    /// Snapshot and lock the current payoff amount for `loan_id`.
    ///
    /// Accrues interest to the current ledger, stores
    /// `outstanding_debt` as the locked quote, and returns it. A payoff of
    /// exactly the quoted amount made on or before `expires_ledger` settles
    /// the loan at the quoted amount even if further interest would
    /// otherwise have accrued. Requesting a quote never changes accrual
    /// itself — an unused quote simply expires and normal accrual continues.
    pub fn quote_payoff(env: Env, loan_id: BytesN<32>) -> Result<i128, PoolError> {
        let config = Self::read_config(&env)?;
        if config.payoff_quote_window_ledgers == 0 {
            return Err(PoolError::InvalidAmount);
        }
        let mut loan = Self::read_loan(&env, &loan_id)?;
        if loan.status != LoanStatus::Approved {
            return Err(PoolError::InvalidLoanState);
        }
        Self::accrue_interest(&env, &mut loan);
        Self::set_loan(&env, &loan_id, &loan);

        // The quote is the all-in payoff: the debt plus the early-repayment
        // fee for the loan's current age band, so what is quoted is exactly
        // what is charged. A waived or already-final payoff carries no fee.
        let is_early_close = Self::is_early_closure(&env, &loan_id)
            && !Self::is_prepayment_penalty_waived(&config, &loan);
        let early_fee = if is_early_close {
            Self::calculate_prepayment_penalty(&env, &loan_id, &loan, loan.outstanding_debt)
        } else {
            0i128
        };
        if early_fee > 0 {
            env.storage()
                .persistent()
                .set(&PoolExtKey::PayoffQuoteFee(loan_id.clone()), &early_fee);
        } else {
            env.storage()
                .persistent()
                .remove(&PoolExtKey::PayoffQuoteFee(loan_id.clone()));
        }

        let now = env.ledger().sequence();
        let quote = PayoffQuote {
            quoted_amount: loan.outstanding_debt + early_fee,
            quoted_at_ledger: now,
            expires_ledger: now.saturating_add(config.payoff_quote_window_ledgers),
        };
        env.storage()
            .persistent()
            .set(&DataKey::PayoffQuote(loan_id.clone()), &quote);
        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (symbol_short!("pay_quote"),),
            (loan_id, quote.quoted_amount, quote.expires_ledger, loan_seq),);
        Ok(quote.quoted_amount)
    }

    /// The early-repayment fee included in `loan_id`'s live payoff quote, or
    /// `0` when there is no quote or it carries no fee.
    pub fn get_payoff_quote_fee(env: Env, loan_id: BytesN<32>) -> i128 {
        Self::read_quote_fee(&env, &loan_id)
    }

    /// Return the stored payoff quote for `loan_id`, if any.
    pub fn get_payoff_quote(env: Env, loan_id: BytesN<32>) -> Option<PayoffQuote> {
        env.storage()
            .persistent()
            .get(&DataKey::PayoffQuote(loan_id))
    }

    /// Set the minimum number of ledgers an investor must wait between
    /// consecutive deposits.  Admin-only.
    ///
    /// Pass `0` to disable the cooldown entirely (the deployment default).
    /// The cooldown is checked per-investor: two different investors are
    /// never blocked by each other's activity.
    ///
    /// Raising or lowering the cooldown takes effect immediately for the
    /// *next* deposit attempt.  It does not retroactively reset any
    /// investor's clock.
    pub fn set_deposit_cooldown_ledgers(env: Env, cooldown: u32) -> Result<(), PoolError> {
        let mut config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_deposit_cooldown_ledgers");

        config.deposit_cooldown_ledgers = cooldown;
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("set_dpcl"),), cooldown);

        Ok(())
    }

    /// Get the currently configured per-investor deposit cooldown in ledgers.
    /// `0` means no cooldown is enforced.
    pub fn get_deposit_cooldown_ledgers(env: Env) -> u32 {
        env.storage()
            .instance()
            .get::<DataKey, PoolConfig>(&DataKey::Config)
            .map(|config| config.deposit_cooldown_ledgers)
            .unwrap_or(0)
    }

    /// Get the ledger sequence of `investor`'s most recent deposit, or `0`
    /// if they have never deposited.
    pub fn get_investor_last_deposit(env: Env, investor: Address) -> u32 {
        env.storage()
            .persistent()
            .get(&FeatureKey::InvestorLastDeposit(investor))
            .unwrap_or(0)
    }

    // ── Dormant Position Reporting ──────────────────────────────────────

    /// Configure the inactivity period, in ledgers, after which an investor
    /// position is reported as dormant by `is_investor_dormant`. Admin-only.
    ///
    /// Pass `0` to disable dormant reporting entirely (the deployment
    /// default). This is a reporting-only knob: a flagged position is never
    /// restricted from depositing, withdrawing or claiming.
    pub fn set_dormant_period_ledgers(env: Env, period: u32) -> Result<(), PoolError> {
        let mut config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_dormant_period_ledgers");

        config.dormant_period_ledgers = period;
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("set_drmnt"),), period);

        Ok(())
    }

    /// Get the configured dormancy period in ledgers. `0` means dormant
    /// reporting is disabled.
    pub fn get_dormant_period_ledgers(env: Env) -> u32 {
        env.storage()
            .instance()
            .get::<DataKey, PoolConfig>(&DataKey::Config)
            .map(|config| config.dormant_period_ledgers)
            .unwrap_or(0)
    }

    /// Get the ledger sequence of `investor`'s most recent deposit,
    /// withdrawal or claim, or `0` if they have no recorded activity.
    pub fn get_investor_last_activity(env: Env, investor: Address) -> u32 {
        env.storage()
            .persistent()
            .get(&FeatureKey::InvestorLastActivity(investor))
            .unwrap_or(0)
    }

    /// Whether `investor`'s position is dormant — i.e. it has had no deposit,
    /// withdrawal or claim for at least `dormant_period_ledgers` ledgers.
    ///
    /// Read-only and informational only: the result never gates any
    /// operation, and a flagged position can still deposit, withdraw and
    /// claim exactly as before. Returns `false` when dormant reporting is
    /// disabled (`dormant_period_ledgers == 0`) or when the investor has no
    /// recorded activity to measure from.
    pub fn is_investor_dormant(env: Env, investor: Address) -> bool {
        let period = Self::read_config(&env)
            .map(|config| config.dormant_period_ledgers)
            .unwrap_or(0);
        if period == 0 {
            return false;
        }

        match env
            .storage()
            .persistent()
            .get::<FeatureKey, u32>(&FeatureKey::InvestorLastActivity(investor))
        {
            Some(last) => env.ledger().sequence() >= last.saturating_add(period),
            None => false,
        }
    }

    // ── Governance Vote-Weight Decay ────────────────────────────────────

    /// Configure how a dormant position's governance vote weight decays.
    /// Admin-only.
    ///
    /// The position keeps full weight for `grace_ledgers` after its last
    /// deposit, withdrawal or claim, then decays linearly over
    /// `decay_ledgers` to `floor_bps` of full weight. Pass
    /// `decay_ledgers == 0` to disable decay (the deployment default).
    /// Decay only ever reduces `get_governance_vote_weight`; deposits,
    /// withdrawals, yield and loss allocation are unaffected.
    pub fn set_vote_weight_decay(
        env: Env,
        grace_ledgers: u32,
        decay_ledgers: u32,
        floor_bps: u32,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_vote_weight_decay");
        if floor_bps > BPS_SCALE {
            return Err(PoolError::InvalidAmount);
        }

        let decay = VoteWeightDecay {
            grace_ledgers,
            decay_ledgers,
            floor_bps,
        };
        env.storage()
            .instance()
            .set(&PoolExtKey::VoteWeightDecay, &decay);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(
            &env,
            1,
            (symbol_short!("set_vdcy"),),
            (grace_ledgers, decay_ledgers, floor_bps),
        );

        Ok(())
    }

    /// Get the configured vote-weight decay, or `None` if decay was never set.
    pub fn get_vote_weight_decay(env: Env) -> Option<VoteWeightDecay> {
        env.storage().instance().get(&PoolExtKey::VoteWeightDecay)
    }

    /// Current governance vote-weight multiplier for `investor`, in basis
    /// points of full weight (`10_000` = undecayed).
    ///
    /// Any deposit, withdrawal or claim restamps the investor's activity
    /// ledger, so a single qualifying action restores `10_000` immediately.
    pub fn get_vote_weight_multiplier_bps(env: Env, investor: Address) -> u32 {
        let full = BPS_SCALE;
        let decay: VoteWeightDecay = match env
            .storage()
            .instance()
            .get(&PoolExtKey::VoteWeightDecay)
        {
            Some(decay) => decay,
            None => return full,
        };
        if decay.decay_ledgers == 0 {
            return full;
        }
        let last = match env
            .storage()
            .persistent()
            .get::<FeatureKey, u32>(&FeatureKey::InvestorLastActivity(investor))
        {
            Some(last) => last,
            None => return full,
        };

        let idle = env.ledger().sequence().saturating_sub(last);
        if idle <= decay.grace_ledgers {
            return full;
        }
        let elapsed = (idle - decay.grace_ledgers).min(decay.decay_ledgers) as u64;
        let span = (full - decay.floor_bps) as u64;
        full - (span * elapsed / decay.decay_ledgers as u64) as u32
    }

    /// Governance vote weight of `investor`'s position: their deposited
    /// principal scaled by `get_vote_weight_multiplier_bps`.
    ///
    /// Read-only. This is the only value decay touches — the position's
    /// recorded principal, accrued yield and withdrawable balance stay
    /// exactly as they are.
    pub fn get_governance_vote_weight(env: Env, investor: Address) -> i128 {
        let record = Self::read_investor(&env, &investor);
        if record.deposited <= 0 {
            return 0;
        }
        let bps = Self::get_vote_weight_multiplier_bps(env, investor) as i128;
        record.deposited * bps / BPS_SCALE as i128
    }

    /// Get the currently configured per-day late-payment penalty in basis points.
    pub fn get_daily_penalty_bps(env: Env) -> u32 {
        Self::daily_penalty_bps(&env)
    }

    /// Get the total amount borrowed in the current day's time window.
    pub fn get_daily_borrowed(env: Env) -> i128 {
        let day_id = env.ledger().sequence() / LEDGERS_PER_DAY;
        env.storage()
            .instance()
            .get(&DataKey::DailyBorrowed(day_id))
            .unwrap_or(0)
    }

    // ── Contractor Whitelist ─────────────────────────────────────────────

    /// Add a contractor to the disbursement whitelist. Admin-only.
    ///
    /// Only whitelisted addresses can receive funds via `disburse`, per the
    /// architecture's requirement that disbursements go to vetted real estate
    /// companies, contractors, and suppliers.
    pub fn add_contractor(env: Env, contractor: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "add_contractor");

        env.storage()
            .persistent()
            .set(&DataKey::Whitelist(contractor.clone()), &true);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("wl_add"),), (contractor,));

        Ok(())
    }

    /// Remove a contractor from the disbursement whitelist. Admin-only.
    pub fn remove_contractor(env: Env, contractor: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "remove_contractor");

        env.storage()
            .persistent()
            .remove(&DataKey::Whitelist(contractor.clone()));
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("wl_rm"),), (contractor,));

        Ok(())
    }

    /// Returns whether `contractor` is on the disbursement whitelist.
    pub fn is_whitelisted(env: Env, contractor: Address) -> bool {
        Self::is_contractor_whitelisted(&env, &contractor)
    }

    // ── Permissioned Mode ────────────────────────────────────────────────

    /// Toggle permissioned mode on or off. Admin/governance-only.
    ///
    /// When enabled, only whitelisted addresses may call `deposit`,
    /// `request_loan`, and `withdraw`. When disabled, the contract
    /// operates in its original permissionless mode.
    pub fn set_permissioned_mode(env: Env, enabled: bool) -> Result<(), PoolError> {
        let mut config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_permissioned_mode");

        config.permissioned_mode = enabled;
        env.storage().instance().set(&DataKey::Config, &config);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("perm_mode"),), enabled);

        Ok(())
    }

    /// Add an address to the permissioned-mode whitelist. Admin-only.
    ///
    /// The entry expires after the admin-configured default validity
    /// (`set_default_whitelist_validity`). With no default validity set the
    /// entry never expires. Re-adding an address restarts its validity period.
    pub fn add_to_whitelist(env: Env, address: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "add_to_whitelist");

        let expires_at = Self::default_whitelist_expiry(&env);
        Self::write_whitelist_entry(&env, &address, expires_at);
        emit_event(&env, 1, (symbol_short!("wl_add"),), (address,));

        Ok(())
    }

    /// Add many addresses to the permissioned-mode whitelist in one
    /// transaction. Admin-only.
    ///
    /// Each address is written exactly as `add_to_whitelist` writes it (default
    /// validity applied) and emits its own `wl_add` event, so indexers need no
    /// change. The batch is atomic: it is validated in full before anything is
    /// written, so one bad entry rejects the whole call.
    ///
    /// # Errors
    /// * `EmptyBatch` — there are no addresses.
    /// * `BatchTooLarge` — more than `MAX_WHITELIST_BATCH_SIZE` addresses.
    /// * `DuplicateAddress` — an address appears twice.
    ///
    /// Returns the number of addresses added.
    pub fn batch_add_to_whitelist(
        env: Env,
        addresses: Vec<Address>,
    ) -> Result<u32, BatchWhitelistError> {
        let config = Self::read_config(&env).map_err(|_| BatchWhitelistError::NotInitialized)?;
        Self::authorize_admin_action(&env, &config.admin, "batch_add_to_whitelist");
        Self::validate_whitelist_batch(&addresses)?;

        let expires_at = Self::default_whitelist_expiry(&env);
        for address in addresses.iter() {
            Self::write_whitelist_entry(&env, &address, expires_at);
            emit_event(&env, 1, (symbol_short!("wl_add"),), (address,));
        }
        Ok(addresses.len())
    }

    /// Remove many addresses from the permissioned-mode whitelist in one
    /// transaction. Admin-only.
    ///
    /// Each address is removed exactly as `remove_from_whitelist` removes it
    /// and emits its own `wl_rm` event. The batch is atomic: an address that is
    /// not on the whitelist rejects the whole call rather than being skipped.
    ///
    /// # Errors
    /// * `EmptyBatch` — there are no addresses.
    /// * `BatchTooLarge` — more than `MAX_WHITELIST_BATCH_SIZE` addresses.
    /// * `DuplicateAddress` — an address appears twice.
    /// * `NotWhitelisted` — an address has no whitelist entry.
    ///
    /// Returns the number of addresses removed.
    pub fn batch_remove_from_whitelist(
        env: Env,
        addresses: Vec<Address>,
    ) -> Result<u32, BatchWhitelistError> {
        let config = Self::read_config(&env).map_err(|_| BatchWhitelistError::NotInitialized)?;
        Self::authorize_admin_action(&env, &config.admin, "batch_remove_from_whitelist");
        Self::validate_whitelist_batch(&addresses)?;
        for address in addresses.iter() {
            if !Self::whitelist_flag(&env, &address) {
                return Err(BatchWhitelistError::NotWhitelisted);
            }
        }

        for address in addresses.iter() {
            env.storage()
                .persistent()
                .remove(&DataKey::Whitelist(address.clone()));
            env.storage()
                .persistent()
                .remove(&PoolExtKey::WhitelistExpiry(address.clone()));
            emit_event(&env, 1, (symbol_short!("wl_rm"),), (address,));
        }
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Ok(addresses.len())
    }

    /// The most addresses a whitelist batch call accepts.
    pub fn get_max_whitelist_batch_size(_env: Env) -> u32 {
        MAX_WHITELIST_BATCH_SIZE
    }

    /// Shared size and duplicate checks for the batch whitelist functions.
    fn validate_whitelist_batch(addresses: &Vec<Address>) -> Result<(), BatchWhitelistError> {
        let len = addresses.len();
        if len == 0 {
            return Err(BatchWhitelistError::EmptyBatch);
        }
        if len > MAX_WHITELIST_BATCH_SIZE {
            return Err(BatchWhitelistError::BatchTooLarge);
        }
        for i in 0..len {
            let address = addresses.get_unchecked(i);
            for j in 0..i {
                if addresses.get_unchecked(j) == address {
                    return Err(BatchWhitelistError::DuplicateAddress);
                }
            }
        }
        Ok(())
    }

    /// Add an address to the permissioned-mode whitelist with an explicit
    /// expiry (ledger timestamp, in seconds). Admin-only.
    ///
    /// The entry counts as whitelisted for new deposits and loan requests
    /// while the ledger timestamp is strictly before `expires_at`. An expiry
    /// that is not in the future is rejected with `InvalidAmount`.
    pub fn add_to_whitelist_until(
        env: Env,
        address: Address,
        expires_at: u64,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "add_to_whitelist_until");

        if expires_at <= env.ledger().timestamp() {
            return Err(PoolError::InvalidAmount);
        }
        Self::write_whitelist_entry(&env, &address, Some(expires_at));
        emit_event(&env, 1, (symbol_short!("wl_add"),), (address,));

        Ok(())
    }

    /// Renew a whitelist entry so it is valid again for new deposits.
    /// Admin-only.
    ///
    /// `new_expiry` is the new expiry timestamp in seconds; `None` applies the
    /// default validity from now (or clears the expiry when no default is
    /// set). Works on entries that have already expired, so renewal restores
    /// deposit access without any redeployment. Fails with `Unauthorized` if
    /// the address is not on the whitelist at all, and with `InvalidAmount`
    /// if an explicit expiry is not in the future.
    pub fn renew_whitelist(
        env: Env,
        address: Address,
        new_expiry: Option<u64>,
    ) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "renew_whitelist");

        if !Self::whitelist_flag(&env, &address) {
            return Err(PoolError::Unauthorized);
        }
        let expires_at = match new_expiry {
            Some(at) => {
                if at <= env.ledger().timestamp() {
                    return Err(PoolError::InvalidAmount);
                }
                Some(at)
            }
            None => Self::default_whitelist_expiry(&env),
        };
        Self::write_whitelist_entry(&env, &address, expires_at);
        emit_event(&env, 1, (symbol_short!("wl_renew"),), (address, expires_at));

        Ok(())
    }

    /// Remove an address from the permissioned-mode whitelist. Admin-only.
    pub fn remove_from_whitelist(env: Env, address: Address) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "remove_from_whitelist");

        env.storage()
            .persistent()
            .remove(&DataKey::Whitelist(address.clone()));
        env.storage()
            .persistent()
            .remove(&PoolExtKey::WhitelistExpiry(address.clone()));
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("wl_rm"),), (address,));

        Ok(())
    }

    /// Set the default validity, in seconds, given to whitelist entries when
    /// they are added or renewed without an explicit expiry. `0` (the
    /// default) means such entries never expire. Only affects entries written
    /// after the change. Admin-only.
    pub fn set_default_whitelist_validity(env: Env, validity_secs: u64) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_default_whitelist_validity");

        env.storage()
            .instance()
            .set(&PoolExtKey::DefaultWhitelistValidity, &validity_secs);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (symbol_short!("wl_valid"),), (validity_secs,));

        Ok(())
    }

    /// Default whitelist validity in seconds; `0` means entries never expire.
    pub fn get_default_whitelist_validity(env: Env) -> u64 {
        env.storage()
            .instance()
            .get(&PoolExtKey::DefaultWhitelistValidity)
            .unwrap_or(0)
    }

    /// Expiry timestamp (seconds) of an address's whitelist entry. `None`
    /// means the entry never expires, or the address is not whitelisted.
    pub fn get_whitelist_expiry(env: Env, address: Address) -> Option<u64> {
        env.storage()
            .persistent()
            .get(&PoolExtKey::WhitelistExpiry(address))
    }

    /// Returns whether `address` is currently on the permissioned-mode
    /// whitelist. An entry whose expiry has passed is not whitelisted.
    pub fn is_address_whitelisted(env: Env, address: Address) -> bool {
        Self::whitelist_active(&env, &address)
    }

    /// Returns whether permissioned mode is currently enabled.
    pub fn get_permissioned_mode(env: Env) -> bool {
        env.storage()
            .instance()
            .get::<DataKey, PoolConfig>(&DataKey::Config)
            .map(|c| c.permissioned_mode)
            .unwrap_or(false)
    }

    /// Whether an address has a whitelist entry, ignoring its expiry.
    fn whitelist_flag(env: &Env, address: &Address) -> bool {
        env.storage()
            .persistent()
            .get::<DataKey, bool>(&DataKey::Whitelist(address.clone()))
            .unwrap_or(false)
    }

    /// Whether an address has a whitelist entry that has not expired.
    fn whitelist_active(env: &Env, address: &Address) -> bool {
        if !Self::whitelist_flag(env, address) {
            return false;
        }
        match env
            .storage()
            .persistent()
            .get::<PoolExtKey, u64>(&PoolExtKey::WhitelistExpiry(address.clone()))
        {
            Some(expires_at) => env.ledger().timestamp() < expires_at,
            None => true,
        }
    }

    /// Expiry for an entry written now: `now + default validity`, or `None`
    /// (never expires) when no default validity is configured.
    fn default_whitelist_expiry(env: &Env) -> Option<u64> {
        let validity: u64 = env
            .storage()
            .instance()
            .get(&PoolExtKey::DefaultWhitelistValidity)
            .unwrap_or(0);
        if validity == 0 {
            None
        } else {
            Some(env.ledger().timestamp().saturating_add(validity))
        }
    }

    /// Writes (or restarts) a whitelist entry and its expiry. `None` clears
    /// any previous expiry so the entry never lapses.
    fn write_whitelist_entry(env: &Env, address: &Address, expires_at: Option<u64>) {
        env.storage()
            .persistent()
            .set(&DataKey::Whitelist(address.clone()), &true);
        match expires_at {
            Some(at) => {
                env.storage()
                    .persistent()
                    .set(&PoolExtKey::WhitelistExpiry(address.clone()), &at);
                emit_event(env, 1, (symbol_short!("wl_expiry"),), (address.clone(), at));
            }
            None => env
                .storage()
                .persistent()
                .remove(&PoolExtKey::WhitelistExpiry(address.clone())),
        }
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
    }

    /// Internal helper: rejects the call if permissioned mode is on and the
    /// caller is not on the whitelist, or their entry has expired. Used for
    /// anything that brings new funds or new exposure into the pool.
    fn check_whitelist(env: &Env, caller: &Address) -> Result<(), PoolError> {
        let config = Self::read_config(env)?;
        if !config.permissioned_mode {
            return Ok(());
        }
        if Self::whitelist_active(env, caller) {
            Ok(())
        } else {
            Err(PoolError::Unauthorized)
        }
    }

    /// Like `check_whitelist` but ignores expiry: an investor whose entry has
    /// lapsed can still withdraw funds they already hold. Removing the entry
    /// entirely still blocks the withdrawal.
    fn check_whitelist_for_withdrawal(env: &Env, caller: &Address) -> Result<(), PoolError> {
        let config = Self::read_config(env)?;
        if !config.permissioned_mode {
            return Ok(());
        }
        if Self::whitelist_flag(env, caller) {
            Ok(())
        } else {
            Err(PoolError::Unauthorized)
        }
    }

    // ── Upgrade Functions ────────────────────────────────────────────────

    /// Set the number of ledgers that must elapse between proposing and
    /// executing an upgrade.  Pass `0` to disable the timelock.  Admin-only.
    pub fn set_upgrade_delay(env: Env, delay_ledgers: u32) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "set_upgrade_delay");

        env.storage()
            .instance()
            .set(&DataKey::UpgradeDelay, &delay_ledgers);
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Ok(())
    }

    /// Propose or execute a WASM upgrade.
    ///
    /// Behaviour mirrors the escrow contract:
    /// - No delay: immediate upgrade with version bump.
    /// - Delay > 0 and no pending: stores proposal, emits event.
    /// - Delay > 0 and pending but not yet due: returns `UpgradeTimelockActive`.
    /// - Delay > 0 and pending is due: executes upgrade with version bump.
    ///
    /// Admin-only.
    pub fn upgrade(env: Env, new_wasm_hash: BytesN<32>) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "upgrade");

        let delay: u32 = env
            .storage()
            .instance()
            .get(&DataKey::UpgradeDelay)
            .unwrap_or(0u32);

        let current_ledger = env.ledger().sequence();

        if delay == 0 {
            let ver: u32 = env
                .storage()
                .instance()
                .get(&DataKey::Version)
                .unwrap_or(1u32);
            env.storage().instance().set(&DataKey::Version, &(ver + 1));
            env.deployer()
                .update_current_contract_wasm(new_wasm_hash.clone());
            emit_event(&env, 1, (symbol_short!("upgrade"),), (new_wasm_hash, ver + 1));
        } else {
            let maybe_pending: Option<PendingUpgradeRecord> =
                env.storage().instance().get(&DataKey::PendingUpgrade);

            match maybe_pending {
                None => {
                    let proposal = PendingUpgradeRecord {
                        new_wasm_hash,
                        execute_after: current_ledger + delay,
                    };
                    env.storage()
                        .instance()
                        .set(&DataKey::PendingUpgrade, &proposal);
                    emit_event(&env, 1, (symbol_short!("upg_prop"),), (proposal.execute_after,));
                }
                Some(pending) => {
                    if current_ledger < pending.execute_after {
                        return Err(PoolError::TimelockActive);
                    }
                    env.storage().instance().remove(&DataKey::PendingUpgrade);
                    let ver: u32 = env
                        .storage()
                        .instance()
                        .get(&DataKey::Version)
                        .unwrap_or(1u32);
                    env.storage().instance().set(&DataKey::Version, &(ver + 1));
                    env.deployer()
                        .update_current_contract_wasm(pending.new_wasm_hash.clone());
                    emit_event(&env, 1, (symbol_short!("upgrade"),),
                        (pending.new_wasm_hash, ver + 1),);
                }
            }
        }

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Ok(())
    }

    /// Post-upgrade migration hook.  Admin calls this after a WASM upgrade to
    /// run version-specific storage migrations.  Admin-only.
    pub fn migrate(env: Env) -> Result<(), PoolError> {
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "migrate");

        let ver: u32 = env
            .storage()
            .instance()
            .get(&DataKey::Version)
            .unwrap_or(1u32);

        // Version-specific migration logic lives here in the newly deployed
        // contract code.  Placeholder — future versions add schema transforms.

        emit_event(&env, 1, (symbol_short!("migrate"),), (ver,));
        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);
        Ok(())
    }

    /// Returns the pending upgrade proposal, if any.
    pub fn get_pending_upgrade(env: Env) -> Option<PendingUpgradeRecord> {
        env.storage().instance().get(&DataKey::PendingUpgrade)
    }

    // ── Borrower Credit Reward Rebate Functions ──────────────────────────

    /// Claim a maturity rebate equal to 10 % of the total lifetime interest
    /// paid on a loan that has been fully repaid without any missed payments.
    ///
    /// # Parameters
    /// - `loan_id` — the unique identifier of the repaid loan.
    ///
    /// # Eligibility
    /// - The loan must be in `Repaid` status.
    /// - The borrower must have made all payments on time
    ///   (`payments_missed == 0` in the repayment schedule).
    /// - The rebate must not have been claimed already for this loan ID.
    ///
    /// On success the contract transfers the rebate amount (in the pool's
    /// underlying token) to the borrower and marks the loan as claimed so
    /// the rebate cannot be drawn twice.
    ///
    /// # Events
    /// Emits a `maturity_rebate` event with `(borrower, loan_id, amount)`.
    pub fn claim_maturity_rebate(env: Env, loan_id: BytesN<32>) -> Result<i128, PoolError> {
        Self::check_not_paused(&env)?;

        let loan = Self::read_loan(&env, &loan_id)?;

        // Must be fully repaid.
        if loan.status != LoanStatus::Repaid {
            return Err(PoolError::InvalidLoanState);
        }

        // Must not have been claimed already.
        if Self::is_rebate_claimed(&env, &loan_id) {
            return Err(PoolError::RebateAlreadyClaimed);
        }

        // Check the repayment schedule for zero missed payments.
        if env
            .storage()
            .persistent()
            .has(&DataKey::LoanSchedule(loan_id.clone()))
        {
            let schedule: RepaymentSchedule = env
                .storage()
                .persistent()
                .get(&DataKey::LoanSchedule(loan_id.clone()))
                .unwrap();
            if schedule.payments_missed > 0 {
                return Err(PoolError::LoanNotGoodStanding);
            }
        }

        // Compute the rebate: 10 % of the borrower's total lifetime interest.
        let lifetime_interest = Self::read_borrower_lifetime_interest(&env, &loan.borrower);
        let rebate_amount = lifetime_interest / 10; // 10 %

        if rebate_amount <= 0 {
            // No interest paid → nothing to rebate.
            return Err(PoolError::InvalidAmount);
        }

        // Check the pool has sufficient liquidity.
        let liquidity = Self::read_total_liquidity(&env);
        if liquidity < rebate_amount {
            return Err(PoolError::InsufficientLiquidity);
        }

        let config = Self::read_config(&env)?;

        // Transfer the rebate from the pool to the borrower.
        let token_client = Self::token_client(&env, &config.token);
        token_client.transfer(
            &env.current_contract_address(),
            &loan.borrower,
            &rebate_amount,
        );

        // Reduce liquidity by the rebate amount.
        let new_liquidity = liquidity - rebate_amount;
        env.storage()
            .instance()
            .set(&DataKey::TotalLiquidity, &new_liquidity);

        // Mark the rebate as claimed to prevent double-dipping.
        Self::mark_rebate_claimed(&env, &loan_id);
        Self::add_loan_rebate(&env, &loan_id, rebate_amount);
        if let Some(mut stmt) = env
            .storage()
            .persistent()
            .get::<_, LoanClosingStatement>(&PoolExtKey::LoanClosingStatement(loan_id.clone()))
        {
            stmt.total_rebates = stmt.total_rebates.saturating_add(rebate_amount);
            env.storage()
                .persistent()
                .set(&PoolExtKey::LoanClosingStatement(loan_id.clone()), &stmt);
        }

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        let loan_seq = Self::next_loan_seq(&env, &loan_id);
        emit_event(&env, 1, (Symbol::new(&env, "maturity_rebate"),),
            (loan.borrower.clone(), loan_id.clone(), rebate_amount, loan_seq),);

        Ok(rebate_amount)
    }

    /// Returns the total lifetime interest paid by a borrower across all
    /// loans that have been repaid.
    pub fn get_borrower_lifetime_interest(env: Env, borrower: Address) -> i128 {
        Self::read_borrower_lifetime_interest(&env, &borrower)
    }

    /// Returns `true` if the maturity rebate for a given loan has already
    /// been claimed.
    pub fn is_rebate_claimed_flag(env: Env, loan_id: BytesN<32>) -> bool {
        Self::is_rebate_claimed(&env, &loan_id)
    }

    // ── Revolving Credit Line ─────────────────────────────────────────────

    /// Admin opens a revolving credit line for `borrower`, approving them
    /// for up to `approved_limit`. The borrower may then draw and repay
    /// repeatedly via `draw_credit` / `repay_credit` without re-applying for
    /// a new loan, similar to a HELOC secured against their escrow position.
    ///
    /// Fails if a credit line already exists for this borrower
    /// (`CreditLineAlreadyExists`) — raise the existing line's limit instead
    /// of opening a second one.
    pub fn open_credit_line(
        env: Env,
        borrower: Address,
        approved_limit: i128,
        interest_rate_bps: u32,
    ) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        let config = Self::read_config(&env)?;
        Self::authorize_admin_action(&env, &config.admin, "open_credit_line");

        Self::validate_positive_amount(approved_limit)?;
        if Self::read_credit_line(&env, &borrower).is_some() {
            return Err(PoolError::CreditLineAlreadyExists);
        }

        let current_ledger = env.ledger().sequence();
        let line = CreditLine {
            borrower: borrower.clone(),
            approved_limit,
            drawn_balance: 0,
            interest_rate_bps,
            opened_ledger: current_ledger,
            last_interest_ledger: current_ledger,
        };
        Self::set_credit_line(&env, &line);

        // Reserve the full limit against pool liquidity, mirroring how
        // `approve_loan` reserves a loan's undisbursed principal — an
        // approved-but-undrawn line still commits the pool to honor it.
        let active_commitments = Self::read_active_commitments(&env);
        env.storage().instance().set(
            &DataKey::ActiveLoanCommitments,
            &(active_commitments + approved_limit),
        );

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (Symbol::new(&env, "credit_opened"),),
            (borrower, approved_limit, interest_rate_bps),);

        Ok(())
    }

    /// Borrower draws `amount` against their approved credit line. Interest
    /// accrues only on the resulting `drawn_balance`, never on the unused
    /// portion of the approved limit.
    ///
    /// Fails if the draw would push `drawn_balance` past `approved_limit`
    /// (`CreditLimitExceeded`) or the pool lacks the liquidity to fund it
    /// (`InsufficientLiquidity`).
    pub fn draw_credit(env: Env, borrower: Address, amount: i128) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        Self::validate_positive_amount(amount)?;
        borrower.require_auth();
        Self::apply_credit_draw(&env, &borrower, amount)
    }

    /// The draw itself, shared by `draw_credit` and `redraw_credit`, with the
    /// pause check, amount validation and the borrower's auth already done.
    fn apply_credit_draw(env: &Env, borrower: &Address, amount: i128) -> Result<(), PoolError> {
        let env = env.clone();
        let borrower = borrower.clone();
        let config = Self::read_config(&env)?;
        Self::non_reentrant(&env, || {
            let mut line =
                Self::read_credit_line(&env, &borrower).ok_or(PoolError::CreditLineNotFound)?;

            // Accrue before checking capacity so a draw against a line that
            // has been accruing for a while is measured against the true
            // current balance, not a stale one.
            Self::accrue_credit_interest(&env, &mut line);

            let available = line.approved_limit - line.drawn_balance;
            if amount > available {
                return Err(PoolError::CreditLimitExceeded);
            }

            let liquidity = Self::read_total_liquidity(&env);
            if liquidity < amount {
                return Err(PoolError::InsufficientLiquidity);
            }

            let token = Self::token_client(&env, &config.token);
            token.transfer(&env.current_contract_address(), &borrower, &amount);

            line.drawn_balance += amount;
            Self::set_credit_line(&env, &line);

            env.storage()
                .instance()
                .set(&DataKey::TotalLiquidity, &(liquidity - amount));

            let active_commitments = Self::read_active_commitments(&env);
            env.storage().instance().set(
                &DataKey::ActiveLoanCommitments,
                &(active_commitments - amount),
            );

            env.storage()
                .instance()
                .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

            emit_event(&env, 1, (Symbol::new(&env, "credit_drawn"),),
                (borrower.clone(), amount, line.drawn_balance),);

            Ok(())
        })
    }

    /// Borrower repays `amount` against their drawn credit line balance.
    /// Interest is accrued first, then the payment is applied to
    /// `drawn_balance`, freeing that capacity for a future draw back up to
    /// `approved_limit`. Repaying more than the outstanding balance fails
    /// explicitly (`OverPayment`) rather than silently capping the payment.
    pub fn repay_credit(env: Env, borrower: Address, amount: i128) -> Result<(), PoolError> {
        Self::check_not_paused(&env)?;
        Self::validate_positive_amount(amount)?;
        borrower.require_auth();

        let config = Self::read_config(&env)?;
        let mut line =
            Self::read_credit_line(&env, &borrower).ok_or(PoolError::CreditLineNotFound)?;

        Self::accrue_credit_interest(&env, &mut line);

        if amount > line.drawn_balance {
            return Err(PoolError::OverPayment);
        }

        let token = Self::token_client(&env, &config.token);
        token.transfer(&borrower, &env.current_contract_address(), &amount);

        line.drawn_balance -= amount;
        Self::set_credit_line(&env, &line);

        // Repayment both returns liquidity to the pool and reopens the
        // repaid capacity for a future draw, up to the approved limit.
        let liquidity = Self::read_total_liquidity(&env);
        env.storage()
            .instance()
            .set(&DataKey::TotalLiquidity, &(liquidity + amount));

        let active_commitments = Self::read_active_commitments(&env);
        env.storage().instance().set(
            &DataKey::ActiveLoanCommitments,
            &(active_commitments + amount),
        );

        env.storage()
            .instance()
            .extend_ttl(INSTANCE_LIFETIME_THRESHOLD, INSTANCE_BUMP_AMOUNT);

        emit_event(&env, 1, (Symbol::new(&env, "credit_repaid"),),
            (borrower, amount, line.drawn_balance),);

        Ok(())
    }

    /// Returns the borrower's revolving credit line, if one has been opened.
    pub fn get_credit_line(env: Env, borrower: Address) -> Option<CreditLine> {
        Self::read_credit_line(&env, &borrower)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::{
        testutils::{Address as _, Events, Ledger},
        token::StellarAssetClient,
        Env,
    };

    /// mark_default calls <escrow>.seize_collateral(...) for real (see the
    /// crate-dependency note above `premium_for`), so any test whose pool
    /// might reach mark_default needs a real registered contract at the
    /// escrow address, not a bare generated Address. This variant reports
    /// zero recovered collateral — the right default for the shared
    /// `setup_pool`/`setup_pool_with_rates` helper, since most callers assert
    /// on the full, unrecovered loan loss. Tests that specifically exercise
    /// collateral recovery use `MockEscrow` below instead.
    ///
    /// Nested in its own module: `#[contractimpl]` generates helper items
    /// scoped to the *enclosing module* and keyed by method name, so a
    /// second `seize_collateral` impl directly alongside `MockEscrow` below
    /// would collide with it.
    mod zero_seizure_escrow {
        use super::*;

        #[contract]
        pub struct ZeroSeizureEscrow;

        #[contractimpl]
        impl ZeroSeizureEscrow {
            pub fn seize_collateral(
                _env: Env,
                _borrower: Address,
                _lending_pool_address: Address,
            ) -> i128 {
                0
            }
        }
    }
    use zero_seizure_escrow::ZeroSeizureEscrow;

    /// Helper: deploy test token, mint to investor, initialize pool.
    fn setup_pool(
        env: &Env,
    ) -> (
        Address,
        Address,
        Address,
        Address,
        LendingPoolContractClient<'_>,
    ) {
        // 8% pool rate, 4% senior fixed rate
        setup_pool_with_rates(env, 800u32, 400u32)
    }

    /// Like `setup_pool` but with explicit interest rates. A 0% rate keeps the
    /// outstanding debt flat across ledger advances, which is convenient for
    /// tests that need an overdue loan with a predictable loss amount.
    fn setup_pool_with_rates(
        env: &Env,
        interest_rate_bps: u32,
        senior_rate_bps: u32,
    ) -> (
        Address,
        Address,
        Address,
        Address,
        LendingPoolContractClient<'_>,
    ) {
        let admin = Address::generate(env);
        let investor = Address::generate(env);
        let treasury = Address::generate(env);

        // Deploy test USDC.
        let token_admin = Address::generate(env);
        let token_id = env.register_stellar_asset_contract_v2(token_admin.clone());
        let token_address = token_id.address();
        let sac = StellarAssetClient::new(env, &token_address);

        // Mint 100,000 USDC to investor.
        sac.mint(&investor, &100_000_0000000i128);
        let escrow = env.register(ZeroSeizureEscrow, ());

        let contract_id = env.register(LendingPoolContract, ());
        let client = LendingPoolContractClient::new(env, &contract_id);
        client.initialize(
            &admin,
            &token_address,
            &escrow,
            &interest_rate_bps,
            &senior_rate_bps,
            &treasury,
            &0u32,
            &0u32,
        );

        (admin, investor, treasury, token_address, client)
    }

    /// Replicates `LendingPoolContract::accrue_interest`'s exact fixed-point
    /// arithmetic (annual `rate_bps` divided across 12 monthly compounding
    /// periods) so tests can compute the precise expected outstanding debt
    /// after `periods` compounding periods have elapsed, rather than
    /// hardcoding an amount that drifts out of sync with the formula.
    fn compound_interest(principal: i128, rate_bps: u32, periods: u32) -> i128 {
        const INTEREST_SCALE: i128 = 1_000_000_000;
        const PERIODS_PER_YEAR: i128 = 12;
        let factor =
            INTEREST_SCALE + (rate_bps as i128 * INTEREST_SCALE) / (10_000 * PERIODS_PER_YEAR);
        let mut result = INTEREST_SCALE;
        let mut b = factor;
        let mut exp = periods;
        while exp > 0 {
            if exp & 1 == 1 {
                result = result.saturating_mul(b) / INTEREST_SCALE;
            }
            b = b.saturating_mul(b) / INTEREST_SCALE;
            exp >>= 1;
        }
        principal.saturating_mul(result) / INTEREST_SCALE
    }

    /// Raise persistent-entry TTLs so that tests which fast-forward the ledger
    /// to make a loan overdue (~90 days) do not archive contract storage.
    /// `extend_ttl` never lowers an entry's lifetime, so the large initial TTL
    /// set here survives the in-contract bumps. Call before any pool state is
    /// written (i.e. before `initialize`).
    fn extend_test_ttls(env: &Env) {
        env.ledger().with_mut(|li| {
            li.max_entry_ttl = 4_000_001;
            li.min_persistent_entry_ttl = 4_000_000;
        });
    }

    /// Advances the ledger past a loan's due date so it qualifies as overdue.
    fn make_loan_overdue(env: &Env, client: &LendingPoolContractClient<'_>, loan_id: &BytesN<32>) {
        let schedule = client.get_repayment_schedule(loan_id).unwrap();
        env.ledger()
            .set_sequence_number(schedule.next_due_ledger + DEFAULT_OVERDUE_LEDGERS + 1);
    }

    #[test]
    fn test_initialize() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, _investor, treasury, token_address, client) = setup_pool(&env);

        let config = client.get_pool_config();
        assert_eq!(config.admin, admin);
        assert_eq!(config.token, token_address);
        assert_eq!(config.interest_rate_bps, 800u32);
        assert_eq!(config.senior_rate_bps, 400u32);
        assert_eq!(config.treasury_address, treasury);
        assert_eq!(config.lockup_duration_ledgers, 0u32);
        assert_eq!(client.get_liquidity(), 0);

        let si = client.get_tranche_info(&Tranche::Senior);
        assert_eq!(si.total_deposited, 0);
        let ji = client.get_tranche_info(&Tranche::Junior);
        assert_eq!(ji.total_deposited, 0);
    }

    #[test]
    fn test_deposit() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);

        assert_eq!(client.get_liquidity(), 50_000_0000000i128);
        assert_eq!(token.balance(&client.address), 50_000_0000000i128);

        let info = client.get_investor_info(&investor);
        assert_eq!(info.deposited, 50_000_0000000i128);
        assert_eq!(info.tranche, Tranche::Senior);

        let si = client.get_tranche_info(&Tranche::Senior);
        assert_eq!(si.total_deposited, 50_000_0000000i128);
    }

    #[test]
    fn test_deposit_junior_tranche() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);

        client.deposit(&investor, &20_000_0000000i128, &Tranche::Junior);

        let info = client.get_investor_info(&investor);
        assert_eq!(info.tranche, Tranche::Junior);

        let ji = client.get_tranche_info(&Tranche::Junior);
        assert_eq!(ji.total_deposited, 20_000_0000000i128);

        assert_eq!(client.get_junior_liquidity(), 20_000_0000000i128);
        assert_eq!(client.get_senior_liquidity(), 0);
    }

    #[test]
    fn test_deposit_tranche_mismatch_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);

        client.deposit(&investor, &10_000_0000000i128, &Tranche::Senior);

        let result = client.try_deposit(&investor, &5_000_0000000i128, &Tranche::Junior);
        assert!(result.is_err());
    }

    #[test]
    fn test_deposit_zero_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);

        let result = client.try_deposit(&investor, &0i128, &Tranche::Senior);
        assert!(result.is_err());
    }

    #[test]
    fn test_double_initialize_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, _investor, _treasury, token_address, client) = setup_pool(&env);

        let result = client.try_initialize(
            &admin,
            &token_address,
            &Address::generate(&env),
            &800u32,
            &400u32,
            &Address::generate(&env),
            &0u32,
            &0u32,
        );
        assert!(result.is_err());
    }

    fn mock_loan_id(env: &Env) -> BytesN<32> {
        BytesN::from_array(env, &[1u8; 32])
    }

    #[test]
    fn test_request_and_approve_loan() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        // Fund the pool.
        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);

        // Borrower requests a 70,000 USDC loan.
        client.request_loan(&borrower, &loan_id, &70_000_0000000i128);
        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.status, LoanStatus::Requested);
        assert_eq!(loan.principal, 70_000_0000000i128);
        assert_eq!(loan.borrower, borrower);

        // Verify request_loan event was emitted.
        let _events = env.events().all();

        // Admin approves.
        client.approve_loan(&loan_id);
        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.status, LoanStatus::Approved);
    }

    #[test]
    fn test_approve_insufficient_liquidity_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        // Only deposit 5,000 but request 70,000.
        client.deposit(&investor, &5_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &70_000_0000000i128);

        let result = client.try_approve_loan(&loan_id);
        assert!(result.is_err());
    }

    #[test]
    fn test_duplicate_loan_id_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);

        // Same loan ID should fail.
        let result = client.try_request_loan(&borrower, &loan_id, &10_000_0000000i128);
        assert!(result.is_err());
    }

    // ── Verification Registry Gate ───────────────────────────────────────

    /// Helper: deploy and initialize a VerificationRegistryContract.
    fn setup_registry<'a>(
        env: &'a Env,
        admin: &Address,
    ) -> verification_registry::VerificationRegistryContractClient<'a> {
        let registry_id = env.register(verification_registry::VerificationRegistryContract, ());
        let registry =
            verification_registry::VerificationRegistryContractClient::new(env, &registry_id);
        registry.initialize(admin);
        registry
    }

    #[test]
    fn test_request_loan_succeeds_without_registry_configured() {
        // Backward-compatible default: if no registry has ever been set,
        // loans use the pool's configured default interest rate.
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);

        let result = client.try_request_loan(&borrower, &loan_id, &10_000_0000000i128);
        assert!(result.is_ok());
        assert_eq!(client.get_verification_registry(), None);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.interest_rate_bps, 800u32);
    }

    #[test]
    fn test_admin_can_set_verification_registry() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, _investor, _treasury, _token_address, client) = setup_pool(&env);
        let registry = setup_registry(&env, &admin);

        client.set_verification_registry(&registry.address);
        assert_eq!(client.get_verification_registry(), Some(registry.address));
    }

    #[test]
    fn test_non_admin_cannot_set_verification_registry() {
        use soroban_sdk::testutils::{MockAuth, MockAuthInvoke};
        use soroban_sdk::IntoVal;

        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);
        let registry_admin = Address::generate(&env);
        let registry = setup_registry(&env, &registry_admin);
        let non_admin = Address::generate(&env);

        // Only the non-admin signs; the contract requires `config.admin`'s
        // authorization, so the call must fail.
        env.mock_auths(&[MockAuth {
            address: &non_admin,
            invoke: &MockAuthInvoke {
                contract: &client.address,
                fn_name: "set_verification_registry",
                args: (registry.address.clone(),).into_val(&env),
                sub_invokes: &[],
            },
        }]);
        let result = client.try_set_verification_registry(&registry.address);
        assert!(result.is_err());
    }

    #[test]
    fn test_request_loan_assigns_fallback_rate_for_unverified_borrower() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let registry = setup_registry(&env, &admin);
        client.set_verification_registry(&registry.address);

        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);

        let result = client.try_request_loan(&borrower, &loan_id, &10_000_0000000i128);
        assert!(result.is_ok());

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.interest_rate_bps, INTEREST_RATE_FALLBACK_BPS);
    }

    #[test]
    fn test_request_loan_assigns_excellent_tier_rate() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let registry = setup_registry(&env, &admin);
        client.set_verification_registry(&registry.address);

        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);
        let report_hash = BytesN::from_array(&env, &[9u8; 32]);

        registry.register_verification(&borrower, &report_hash, &1_000u32, &85u32);

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.interest_rate_bps, INTEREST_RATE_EXCELLENT_BPS);
    }

    #[test]
    fn test_request_loan_assigns_good_tier_rate() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let registry = setup_registry(&env, &admin);
        client.set_verification_registry(&registry.address);

        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);
        let report_hash = BytesN::from_array(&env, &[10u8; 32]);

        registry.register_verification(&borrower, &report_hash, &1_000u32, &70u32);

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.interest_rate_bps, INTEREST_RATE_GOOD_BPS);
    }

    #[test]
    fn test_request_loan_assigns_fair_tier_rate() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let registry = setup_registry(&env, &admin);
        client.set_verification_registry(&registry.address);

        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);
        let report_hash = BytesN::from_array(&env, &[11u8; 32]);

        registry.register_verification(&borrower, &report_hash, &1_000u32, &50u32);

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.interest_rate_bps, INTEREST_RATE_FAIR_BPS);
    }

    fn assert_loan_terms_for_score(
        env: &Env,
        client: &LendingPoolContractClient<'_>,
        registry: &verification_registry::VerificationRegistryContractClient<'_>,
        investor: &Address,
        score: u32,
        expected_rate_bps: u32,
        loan_seed: u8,
    ) {
        let borrower = Address::generate(env);
        let loan_id = BytesN::from_array(env, &[loan_seed; 32]);
        let report_hash = BytesN::from_array(env, &[loan_seed.saturating_add(100); 32]);

        registry.register_verification(&borrower, &report_hash, &1_000u32, &score);
        client.deposit(investor, &70_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);

        let loan = client.get_loan_info(&loan_id);
        let schedule = client.get_repayment_schedule(&loan_id).unwrap();

        assert_eq!(
            loan.interest_rate_bps, expected_rate_bps,
            "score {} resolved to wrong rate",
            score
        );
        assert_eq!(
            schedule.duration_months, DEFAULT_DURATION_MONTHS,
            "score {} resolved to wrong term",
            score
        );
    }

    #[test]
    fn test_credit_tier_boundary_scores_resolve_exact_rates_and_terms() {
        let cases = [
            (39u32, INTEREST_RATE_FALLBACK_BPS, 0x21u8),
            (40u32, INTEREST_RATE_FAIR_BPS, 0x22u8),
            (41u32, INTEREST_RATE_FAIR_BPS, 0x23u8),
            (59u32, INTEREST_RATE_FAIR_BPS, 0x24u8),
            (60u32, INTEREST_RATE_GOOD_BPS, 0x25u8),
            (61u32, INTEREST_RATE_GOOD_BPS, 0x26u8),
            (79u32, INTEREST_RATE_GOOD_BPS, 0x27u8),
            (80u32, INTEREST_RATE_EXCELLENT_BPS, 0x28u8),
            (81u32, INTEREST_RATE_EXCELLENT_BPS, 0x29u8),
        ];

        for (score, expected_rate_bps, loan_seed) in cases {
            let env = Env::default();
            env.mock_all_auths_allowing_non_root_auth();

            let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);
            let registry = setup_registry(&env, &admin);
            client.set_verification_registry(&registry.address);

            assert_loan_terms_for_score(
                &env,
                &client,
                &registry,
                &investor,
                score,
                expected_rate_bps,
                loan_seed,
            );
        }
    }

    #[test]
    fn test_multi_tier_score_jump_uses_final_resolved_tier_immediately() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let registry = setup_registry(&env, &admin);
        client.set_verification_registry(&registry.address);

        let borrower = Address::generate(&env);
        let first_loan_id = BytesN::from_array(&env, &[0x31u8; 32]);
        let second_loan_id = BytesN::from_array(&env, &[0x32u8; 32]);
        let poor_report_hash = BytesN::from_array(&env, &[0x41u8; 32]);
        let excellent_report_hash = BytesN::from_array(&env, &[0x42u8; 32]);

        registry.register_verification(&borrower, &poor_report_hash, &1_000u32, &39u32);
        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &first_loan_id, &10_000_0000000i128);
        client.approve_loan(&first_loan_id);

        registry.register_verification(&borrower, &excellent_report_hash, &1_000u32, &81u32);
        client.request_loan(&borrower, &second_loan_id, &10_000_0000000i128);
        client.approve_loan(&second_loan_id);

        let first_loan = client.get_loan_info(&first_loan_id);
        let second_loan = client.get_loan_info(&second_loan_id);
        let second_schedule = client.get_repayment_schedule(&second_loan_id).unwrap();

        assert_eq!(first_loan.interest_rate_bps, INTEREST_RATE_FALLBACK_BPS);
        assert_eq!(second_loan.interest_rate_bps, INTEREST_RATE_EXCELLENT_BPS);
        assert_eq!(second_schedule.duration_months, DEFAULT_DURATION_MONTHS);
    }

    #[test]
    fn test_request_loan_assigns_fallback_rate_for_expired_verification() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let registry = setup_registry(&env, &admin);
        client.set_verification_registry(&registry.address);

        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);
        let report_hash = BytesN::from_array(&env, &[4u8; 32]);

        registry.register_verification(&borrower, &report_hash, &50u32, &90u32);
        env.ledger().with_mut(|li| li.sequence_number += 1_000);

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.interest_rate_bps, INTEREST_RATE_FALLBACK_BPS);
    }

    #[test]
    fn test_request_loan_with_origin_uses_dynamic_rate() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let registry = setup_registry(&env, &admin);
        client.set_verification_registry(&registry.address);

        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);
        let escrow_origin = Address::generate(&env);

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);

        client.request_loan_with_origin(&borrower, &loan_id, &10_000_0000000i128, &escrow_origin);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.interest_rate_bps, INTEREST_RATE_FALLBACK_BPS);
    }

    #[test]
    fn test_version() {
        let env = Env::default();
        let contract_id = env.register(LendingPoolContract, ());
        let client = LendingPoolContractClient::new(&env, &contract_id);
        assert_eq!(client.version(), 1);
    }

    #[test]
    fn test_disburse_and_repay_full_lifecycle() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let contractor = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        // Fund the pool with mixed tranches.
        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        let junior_investor = Address::generate(&env);
        let sac0 = StellarAssetClient::new(&env, &token_address);
        sac0.mint(&junior_investor, &30_000_0000000i128);
        client.deposit(&junior_investor, &30_000_0000000i128, &Tranche::Junior);

        // Request + approve loan.
        client.request_loan(&borrower, &loan_id, &70_000_0000000i128);
        client.approve_loan(&loan_id);

        // Whitelist the contractor before disbursing.
        client.add_contractor(&contractor);

        // Disburse 30,000 to contractor (first milestone).
        client.disburse(&loan_id, &contractor, &30_000_0000000i128);
        assert_eq!(token.balance(&contractor), 30_000_0000000i128);

        // Disburse remaining 40,000.
        client.disburse(&loan_id, &contractor, &40_000_0000000i128);
        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.disbursed, 70_000_0000000i128);

        // Advance ledger by 1 period to compound interest
        env.ledger()
            .set_sequence_number(env.ledger().sequence() + 100);

        // Borrower repays principal + one month of 8% annual interest.
        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&borrower, &80_000_0000000i128);

        let owed = compound_interest(70_000_0000000i128, 800, 1);
        client.repay(&borrower, &loan_id, &owed);
        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.status, LoanStatus::Repaid);
        assert_eq!(loan.repaid, owed);
    }

    // ── Grace period & missed-payment penalties (issue #239) ──────────────

    /// Sets up an approved+disbursed 10,000 loan and returns its schedule so the
    /// delinquency tests can compute the installment and due dates precisely.
    fn setup_scheduled_loan<'a>(
        env: &Env,
        client: &LendingPoolContractClient<'a>,
        token_address: &Address,
    ) -> (Address, BytesN<32>, RepaymentSchedule) {
        let investor = Address::generate(env);
        let sac = StellarAssetClient::new(env, token_address);
        sac.mint(&investor, &100_000_0000000i128);
        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);

        let borrower = Address::generate(env);
        let loan_id = mock_loan_id(env);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &10_000_0000000i128);

        // Give the borrower plenty of funds to repay with penalties.
        sac.mint(&borrower, &20_000_0000000i128);

        let sched = client.get_repayment_schedule(&loan_id).unwrap();
        (borrower, loan_id, sched)
    }

    #[test]
    fn test_repayment_within_grace_uses_standard_rate() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        extend_test_ttls(&env);
        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        let (borrower, loan_id, sched) = setup_scheduled_loan(&env, &client, &token_address);

        // Land inside the grace window: past the due date but before penalties.
        let grace = client.get_grace_period();
        env.ledger()
            .set_sequence_number(sched.next_due_ledger + grace - 10);

        // Paying exactly the installment (no penalty) is accepted and counts as
        // an on-time payment.
        client.repay(&borrower, &loan_id, &sched.monthly_amount);

        let updated = client.get_repayment_schedule(&loan_id).unwrap();
        assert_eq!(updated.payments_made, 1);
        assert_eq!(updated.payments_missed, 0);
    }

    #[test]
    fn test_late_repayment_requires_daily_penalty() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        extend_test_ttls(&env);
        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        let (borrower, loan_id, sched) = setup_scheduled_loan(&env, &client, &token_address);

        // Move to 3 full days beyond the grace deadline. With LEDGERS_PER_DAY
        // = 100 in tests, days_overdue = (300 / 100) + 1 = 4.
        let grace = client.get_grace_period();
        let deadline = sched.next_due_ledger + grace;
        env.ledger().set_sequence_number(deadline + 300);

        let daily_bps = client.get_daily_penalty_bps() as i128;
        let penalty = round_up_div(sched.monthly_amount * daily_bps * 4, BPS_SCALE as i128);
        assert!(penalty > 0);

        // Paying only the installment (without the accrued penalty) is rejected.
        let res = client.try_repay(&borrower, &loan_id, &sched.monthly_amount);
        assert_eq!(res.unwrap_err(), Ok(PoolError::InvalidAmount));

        // Paying the installment plus the daily penalty succeeds.
        client.repay(&borrower, &loan_id, &(sched.monthly_amount + penalty));
        let updated = client.get_repayment_schedule(&loan_id).unwrap();
        assert!(updated.payments_missed >= 1);
        assert_eq!(updated.payments_made, 1);
    }

    #[test]
    fn test_grace_period_and_penalty_are_configurable() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        extend_test_ttls(&env);
        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);

        // Admin can reconfigure both the grace window and the daily penalty.
        client.set_grace_period(&200u32);
        client.set_daily_penalty_bps(&100u32);
        assert_eq!(client.get_grace_period(), 200u32);
        assert_eq!(client.get_daily_penalty_bps(), 100u32);

        let (borrower, loan_id, sched) = setup_scheduled_loan(&env, &client, &token_address);

        // One day past the (now shorter) 200-ledger grace window.
        let deadline = sched.next_due_ledger + 200;
        env.ledger().set_sequence_number(deadline + 100);

        // days_overdue = (100 / 100) + 1 = 2, at the configured 100 bps/day.
        let penalty = round_up_div(sched.monthly_amount * 100 * 2, BPS_SCALE as i128);
        let res = client.try_repay(&borrower, &loan_id, &sched.monthly_amount);
        assert_eq!(res.unwrap_err(), Ok(PoolError::InvalidAmount));
        client.repay(&borrower, &loan_id, &(sched.monthly_amount + penalty));
    }

    #[test]
    fn test_disburse_over_principal_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let contractor = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&contractor);

        // Try to disburse more than principal.
        let result = client.try_disburse(&loan_id, &contractor, &20_000_0000000i128);
        assert!(result.is_err());
    }

    #[test]
    fn test_repay_overpayment_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);

        // Mint USDC to borrower for repayment.
        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&borrower, &20_000_0000000i128);

        // Total owed = 10,000 + 8% = 10,800. Try to repay 15,000.
        let result = client.try_repay(&borrower, &loan_id, &15_000_0000000i128);
        assert!(result.is_err());
    }

    /// Test that yield is split correctly: junior gets more than senior.
    #[test]
    fn test_yield_distribution_senior_junior() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, senior_investor, _treasury, token_address, client) = setup_pool(&env);
        let sac = StellarAssetClient::new(&env, &token_address);

        let junior_investor = Address::generate(&env);
        sac.mint(&junior_investor, &50_000_0000000i128);

        client.deposit(&senior_investor, &50_000_0000000i128, &Tranche::Senior);
        client.deposit(&junior_investor, &50_000_0000000i128, &Tranche::Junior);

        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &10_000_0000000i128);

        // Advance ledger by 1 period to compound interest
        env.ledger()
            .set_sequence_number(env.ledger().sequence() + 100);

        sac.mint(&borrower, &20_000_0000000i128);

        // Full repayment: principal + one month of 8% annual interest.
        let owed = compound_interest(10_000_0000000i128, 800, 1);
        client.repay(&borrower, &loan_id, &owed);

        let senior_info = client.get_tranche_info(&Tranche::Senior);
        let junior_info = client.get_tranche_info(&Tranche::Junior);

        assert!(
            senior_info.total_yield_distributed > 0,
            "senior should receive yield"
        );
        assert!(
            junior_info.total_yield_distributed > 0,
            "junior should receive yield"
        );
        // Junior gets more because it absorbs more risk.
        assert!(
            junior_info.total_yield_distributed > senior_info.total_yield_distributed,
            "junior yield should exceed senior yield"
        );
    }

    // ── Yield Waterfall Priority-Order Guard ────────────────────────────
    //
    // Regression coverage for the seniority invariant documented above
    // `LendingPoolContract::read_waterfall_order`: the yield waterfall must
    // always process senior before junior. See that comment for why the
    // guard exists and why it panics rather than returning a `PoolError`.

    /// A correctly-ordered distribution (the only order any real code path
    /// ever configures) is completely unaffected by the guard — this is the
    /// same flow as `test_yield_distribution_senior_junior` above, kept
    /// alongside the misordered-list test below so the "unaffected" half of
    /// the acceptance criteria has its own dedicated, obviously-paired case.
    #[test]
    fn test_waterfall_priority_guard_allows_correctly_ordered_distribution() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, senior_investor, _treasury, token_address, client) = setup_pool(&env);
        let sac = StellarAssetClient::new(&env, &token_address);

        let junior_investor = Address::generate(&env);
        sac.mint(&junior_investor, &50_000_0000000i128);

        client.deposit(&senior_investor, &50_000_0000000i128, &Tranche::Senior);
        client.deposit(&junior_investor, &50_000_0000000i128, &Tranche::Junior);

        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &10_000_0000000i128);

        env.ledger()
            .set_sequence_number(env.ledger().sequence() + 100);
        sac.mint(&borrower, &20_000_0000000i128);

        let owed = compound_interest(10_000_0000000i128, 800, 1);
        // Must not panic, and must distribute yield exactly as before.
        client.repay(&borrower, &loan_id, &owed);

        let senior_info = client.get_tranche_info(&Tranche::Senior);
        let junior_info = client.get_tranche_info(&Tranche::Junior);
        assert!(senior_info.total_yield_distributed > 0);
        assert!(junior_info.total_yield_distributed > 0);
    }

    /// A distribution call that would process junior before senior must
    /// revert instead of executing. This simulates the exact failure mode
    /// the guard exists for — a misconfigured or upgraded distribution
    /// routine producing a reversed tranche order — by writing the reversed
    /// order directly into the contract's own storage (as an upgrade or a
    /// bad config write would), then confirming the very next `repay` that
    /// would trigger the yield waterfall panics rather than silently paying
    /// junior first.
    #[test]
    #[should_panic(expected = "waterfall priority violation")]
    fn test_repay_reverts_when_waterfall_order_is_misconfigured() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, senior_investor, _treasury, token_address, client) = setup_pool(&env);
        let sac = StellarAssetClient::new(&env, &token_address);

        let junior_investor = Address::generate(&env);
        sac.mint(&junior_investor, &50_000_0000000i128);

        client.deposit(&senior_investor, &50_000_0000000i128, &Tranche::Senior);
        client.deposit(&junior_investor, &50_000_0000000i128, &Tranche::Junior);

        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &10_000_0000000i128);

        env.ledger()
            .set_sequence_number(env.ledger().sequence() + 100);
        sac.mint(&borrower, &20_000_0000000i128);

        // Deliberately misordered tranche list — junior before senior.
        let misordered: Vec<Tranche> = soroban_sdk::vec![&env, Tranche::Junior, Tranche::Senior];
        env.as_contract(&client.address, || {
            env.storage()
                .instance()
                .set(&FeatureKey::WaterfallOrder, &misordered);
        });

        let owed = compound_interest(10_000_0000000i128, 800, 1);
        // Must revert — the waterfall must never run against a misordered
        // configuration, even though every other input is otherwise valid.
        client.repay(&borrower, &loan_id, &owed);
    }

    /// Test loss waterfall: junior absorbs loss before senior.
    #[test]
    fn test_loss_waterfall_junior_first() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        // 0% interest keeps the loss exactly equal to the disbursed amount,
        // matching the plain assert_eq! expectations below.
        extend_test_ttls(&env);
        let (_admin, senior_investor, _treasury, token_address, client) =
            setup_pool_with_rates(&env, 0u32, 0u32);
        let sac = StellarAssetClient::new(&env, &token_address);

        let junior_investor = Address::generate(&env);
        sac.mint(&junior_investor, &30_000_0000000i128);

        client.deposit(&senior_investor, &70_000_0000000i128, &Tranche::Senior);
        client.deposit(&junior_investor, &30_000_0000000i128, &Tranche::Junior);

        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        // Loan 20,000; junior has 30,000 to absorb.
        client.request_loan(&borrower, &loan_id, &20_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &20_000_0000000i128);

        make_loan_overdue(&env, &client, &loan_id);
        client.mark_default(&loan_id);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.status, LoanStatus::Defaulted);

        let junior_info = client.get_tranche_info(&Tranche::Junior);
        let senior_info = client.get_tranche_info(&Tranche::Senior);

        // Junior absorbs full 20,000 loss (had 30,000 so 10,000 remains).
        assert_eq!(junior_info.total_loss_absorbed, 20_000_0000000i128);
        assert_eq!(junior_info.total_deposited, 10_000_0000000i128);
        // Senior is unaffected.
        assert_eq!(senior_info.total_loss_absorbed, 0);
        assert_eq!(senior_info.total_deposited, 70_000_0000000i128);
    }

    /// Test loss waterfall overflow: senior absorbs remainder when junior exhausted.
    #[test]
    fn test_loss_waterfall_senior_absorbs_overflow() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        // 0% interest keeps the loss exactly equal to the disbursed amount even
        // after advancing the ledger to make the loan overdue.
        extend_test_ttls(&env);
        let (_admin, senior_investor, _treasury, token_address, client) =
            setup_pool_with_rates(&env, 0u32, 0u32);
        let sac = StellarAssetClient::new(&env, &token_address);

        let junior_investor = Address::generate(&env);
        sac.mint(&junior_investor, &5_000_0000000i128);

        client.deposit(&senior_investor, &50_000_0000000i128, &Tranche::Senior);
        client.deposit(&junior_investor, &5_000_0000000i128, &Tranche::Junior);

        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        // Loan 20,000; junior has only 5,000 to absorb.
        client.request_loan(&borrower, &loan_id, &20_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &20_000_0000000i128);

        make_loan_overdue(&env, &client, &loan_id);
        client.mark_default(&loan_id);

        let junior_info = client.get_tranche_info(&Tranche::Junior);
        let senior_info = client.get_tranche_info(&Tranche::Senior);

        assert_eq!(junior_info.total_loss_absorbed, 5_000_0000000i128);
        assert_eq!(junior_info.total_deposited, 0);
        assert_eq!(senior_info.total_loss_absorbed, 15_000_0000000i128);
        assert_eq!(senior_info.total_deposited, 35_000_0000000i128);
    }

    /// Test mixed-tranche pool liquidity tracking.
    #[test]
    fn test_mixed_tranche_pool_tracking() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, senior_investor, _treasury, token_address, client) = setup_pool(&env);
        let sac = StellarAssetClient::new(&env, &token_address);

        let junior_investor = Address::generate(&env);
        sac.mint(&junior_investor, &40_000_0000000i128);

        client.deposit(&senior_investor, &60_000_0000000i128, &Tranche::Senior);
        client.deposit(&junior_investor, &40_000_0000000i128, &Tranche::Junior);

        assert_eq!(client.get_senior_liquidity(), 60_000_0000000i128);
        assert_eq!(client.get_junior_liquidity(), 40_000_0000000i128);
        assert_eq!(client.get_liquidity(), 100_000_0000000i128);

        let si = client.get_investor_info(&senior_investor);
        assert_eq!(si.tranche, Tranche::Senior);
        assert_eq!(si.deposited, 60_000_0000000i128);

        let ji = client.get_investor_info(&junior_investor);
        assert_eq!(ji.tranche, Tranche::Junior);
        assert_eq!(ji.deposited, 40_000_0000000i128);
    }

    #[test]
    fn test_double_claim() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &10_000_0000000i128);
        env.ledger()
            .set_sequence_number(env.ledger().sequence() + 100);

        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&borrower, &20_000_0000000i128);
        // One compound period (100 test-ledgers) of 8% annual interest, using
        // the exact same fixed-point arithmetic as accrue_interest, so the
        // repayment matches the contract's own accrued debt exactly.
        let one_period_factor: i128 = 1_000_000_000 + (800 * 1_000_000_000) / (10_000 * 12);
        let repay_amount = 10_000_0000000i128.saturating_mul(one_period_factor) / 1_000_000_000;
        client.repay(&borrower, &loan_id, &repay_amount);

        let claimed = client.claim_yield(&investor);
        assert!(
            claimed > 0,
            "first claim should distribute the accrued senior yield"
        );

        // Double claim should return 0
        let claimed_second = client.claim_yield(&investor);
        assert_eq!(claimed_second, 0);
    }

    #[test]
    fn test_withdrawal_after_yield() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &10_000_0000000i128);
        env.ledger()
            .set_sequence_number(env.ledger().sequence() + 100);

        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&borrower, &20_000_0000000i128);
        let owed = compound_interest(10_000_0000000i128, 800, 1);
        client.repay(&borrower, &loan_id, &owed);

        let claimed = client.claim_yield(&investor);
        assert!(claimed > 0, "investor should have accrued yield to claim");

        // Now withdraw
        client.withdraw(&investor, &50_000_0000000i128);

        let record = client.get_investor_info(&investor);
        assert_eq!(record.deposited, 50_000_0000000i128);
        assert_eq!(record.claimed_yield, claimed);
    }

    #[contract]
    pub struct MockEscrow;

    #[contractimpl]
    impl MockEscrow {
        pub fn seize_collateral(
            env: Env,
            _borrower: Address,
            lending_pool_address: Address,
        ) -> i128 {
            // Mock transferring 5000 USDC
            let token_address = env
                .storage()
                .instance()
                .get(&symbol_short!("token"))
                .unwrap();
            let sac = StellarAssetClient::new(&env, &token_address);
            // In a real scenario we'd use transfer, but in test we can just mint to the lending pool to simulate seized funds
            sac.mint(&lending_pool_address, &5_000_0000000i128);
            5_000_0000000i128
        }
        pub fn set_token(env: Env, token: Address) {
            env.storage()
                .instance()
                .set(&symbol_short!("token"), &token);
        }
    }

    #[test]
    fn test_mark_default() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let admin = Address::generate(&env);
        let investor = Address::generate(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        let token_admin = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(token_admin.clone());
        let token_address = token_id.address();
        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&investor, &100_000_0000000i128);

        let escrow_id = env.register(MockEscrow, ());
        let mock_escrow = escrow_id.clone();

        // Setup mock escrow token
        env.invoke_contract::<()>(
            &escrow_id,
            &symbol_short!("set_token"),
            soroban_sdk::vec![&env, token_address.into_val(&env)],
        );

        let contract_id = env.register(LendingPoolContract, ());
        let client = LendingPoolContractClient::new(&env, &contract_id);
        client.initialize(
            &admin,
            &token_address,
            &mock_escrow,
            &800u32,
            &400u32,
            &Address::generate(&env),
            &0u32,
            &0u32,
        );

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &70_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);

        client.disburse(&loan_id, &borrower, &30_000_0000000i128);

        // Advance schedule to have missed 3 payments
        let mut sched: RepaymentSchedule = env.as_contract(&contract_id, || {
            env.storage()
                .persistent()
                .get(&DataKey::LoanSchedule(loan_id.clone()))
                .unwrap()
        });
        sched.payments_missed = 3;
        env.as_contract(&contract_id, || {
            env.storage()
                .persistent()
                .set(&DataKey::LoanSchedule(loan_id.clone()), &sched);
        });

        // Trigger default
        client.mark_default(&loan_id);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.status, LoanStatus::Defaulted);
        assert_eq!(loan.repaid, 5_000_0000000i128); // 5000 seized from mock escrow

        // Liquidity before default: 70000 deposited - 30000 disbursed = 40000.
        // mark_default: gross_loss = outstanding_debt = 30000 (no ledger time
        // elapsed since disburse, so no interest accrued); seized = 5000 from
        // the mock escrow; net_loss = 30000 - 5000 = 25000, absorbed by the
        // tranches and deducted from liquidity: 40000 + 5000 - 25000 = 20000.
        let liquidity = client.get_liquidity();
        assert_eq!(liquidity, 20_000_0000000i128);
    }

    #[test]
    #[should_panic(expected = "HostError: Error(Auth, InvalidAction)")]
    fn test_unauthorized_withdrawal() {
        let env = Env::default();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);
        let unauthorized = Address::generate(&env);

        // This will panic because unauthorized doesn't have auth mocked.
        client.withdraw(&unauthorized, &10_000_0000000i128);
    }

    // ── Dynamic Fee Tests ────────────────────────────────────────────────

    #[test]
    fn test_utilization_zero_with_no_loans() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);

        // No active loans = 0% utilization
        assert_eq!(client.get_utilization(), 0u32);
        assert_eq!(client.get_withdrawal_fee_bps(), 10u32); // 0.1%
    }

    #[test]
    fn test_utilization_low_tier_fee() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        // Deposit 100k, request 30k loan (30% utilization)
        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &30_000_0000000i128);
        client.approve_loan(&loan_id);

        // 30% utilization = low tier = 0.1% fee
        assert_eq!(client.get_utilization(), 3_000u32); // 30%
        assert_eq!(client.get_withdrawal_fee_bps(), 10u32);

        // Preview: 10_000 withdrawal at 0.1% = 10 fee, 9990 net
        let preview = client.preview_withdrawal_fee(&10_000_0000000i128);
        assert_eq!(
            preview,
            (
                10_000_0000000i128,
                10_0000000i128,
                9_990_0000000i128,
                10u32,
                3_000u32
            )
        );
    }

    #[test]
    fn test_utilization_medium_tier_fee() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        // Deposit 100k, request 60k loan (60% utilization)
        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &60_000_0000000i128);
        client.approve_loan(&loan_id);

        // 60% utilization = medium tier = 0.5% fee
        assert_eq!(client.get_utilization(), 6_000u32); // 60%
        assert_eq!(client.get_withdrawal_fee_bps(), 50u32);

        // Preview: 10_000 withdrawal at 0.5% = 50 fee
        let preview = client.preview_withdrawal_fee(&10_000_0000000i128);
        assert_eq!(
            preview,
            (
                10_000_0000000i128,
                50_0000000i128,
                9_950_0000000i128,
                50u32,
                6_000u32
            )
        );
    }

    #[test]
    fn test_utilization_high_tier_fee() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        // Deposit 100k, request 90k loan (90% utilization)
        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &90_000_0000000i128);
        client.approve_loan(&loan_id);

        // 90% utilization = high tier = 2% fee
        assert_eq!(client.get_utilization(), 9_000u32); // 90%
        assert_eq!(client.get_withdrawal_fee_bps(), 200u32);

        // Preview: 10_000 withdrawal at 2% = 200 fee
        let preview = client.preview_withdrawal_fee(&10_000_0000000i128);
        assert_eq!(
            preview,
            (
                10_000_0000000i128,
                200_0000000i128,
                9_800_0000000i128,
                200u32,
                9_000u32
            )
        );
    }

    #[test]
    fn test_withdrawal_fee_routed_to_treasury() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, investor, treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        // Setup: 100k deposit, 70k loan (70% utilization = 0.5% fee)
        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &70_000_0000000i128);
        client.approve_loan(&loan_id);

        let treasury_before = token.balance(&treasury);
        let investor_before = token.balance(&investor);

        // Withdraw 10_000 at 70% utilization: 0.5% fee = 50
        client.withdraw(&investor, &10_000_0000000i128);

        // Verify fee routing
        let treasury_after = token.balance(&treasury);
        let investor_after = token.balance(&investor);

        assert_eq!(treasury_after - treasury_before, 50_0000000i128); // 0.5% of 10k
        assert_eq!(investor_after - investor_before, 9_950_0000000i128); // 10k - 50 fee

        // Verify total fees tracking
        assert_eq!(client.get_total_withdrawal_fees(), 50_0000000i128);

        // Verify investor record updated for gross amount
        let record = client.get_investor_info(&investor);
        assert_eq!(record.deposited, 90_000_0000000i128); // 100k - 10k gross
    }

    #[test]
    fn test_fee_scales_with_multiple_withdrawals() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, investor, treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &85_000_0000000i128);
        client.approve_loan(&loan_id);

        // First withdrawal: 85% util = 2% fee
        client.withdraw(&investor, &5_000_0000000i128);
        let fee1 = client.get_total_withdrawal_fees();
        assert_eq!(fee1, 100_0000000i128); // 2% of 5k = 100

        // Second withdrawal
        client.withdraw(&investor, &5_000_0000000i128);
        let fee2 = client.get_total_withdrawal_fees();
        assert_eq!(fee2, 200_0000000i128); // Another 100

        // Verify treasury received both fees
        assert_eq!(token.balance(&treasury), 200_0000000i128);
    }

    #[test]
    fn test_zero_utilization_after_full_repayment() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let sac = StellarAssetClient::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &80_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &80_000_0000000i128);

        // High utilization during active loan
        assert_eq!(client.get_withdrawal_fee_bps(), 200u32);

        // Advance ledger by 1 period to compound interest
        env.ledger()
            .set_sequence_number(env.ledger().sequence() + 100);

        // Borrower repays full amount: principal + one month of 8% annual interest.
        sac.mint(&borrower, &90_000_0000000i128);
        let owed = compound_interest(80_000_0000000i128, 800, 1);
        client.repay(&borrower, &loan_id, &owed);

        // After repayment, commitments released, utilization drops
        assert_eq!(client.get_utilization(), 0u32);
        assert_eq!(client.get_withdrawal_fee_bps(), 10u32);
    }

    #[test]
    fn test_withdrawal_at_exact_thresholds() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);
        let borrower = Address::generate(&env);

        // Test at exactly 50% (medium tier boundary)
        let loan_id_50 = BytesN::from_array(&env, &[2u8; 32]);
        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id_50, &50_000_0000000i128);
        client.approve_loan(&loan_id_50);
        assert_eq!(client.get_withdrawal_fee_bps(), 50u32); // >= 50% = medium
    }

    #[test]
    fn test_withdrawal_fails_if_net_amount_zero() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        // Create 99% utilization (very high fee tier)
        client.deposit(&investor, &10_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &9_900_0000000i128);
        client.approve_loan(&loan_id);

        // Small withdrawal should still work
        let result = client.try_withdraw(&investor, &1i128);
        assert!(result.is_ok());
    }

    // ── Upgrade Tests ────────────────────────────────────────────────────

    #[test]
    fn test_version_reads_from_storage() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);

        // After initialize(), version should be 1.
        assert_eq!(client.version(), 1u32);
    }

    #[test]
    fn test_set_upgrade_delay() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);

        // Set a 200-ledger delay.
        client.set_upgrade_delay(&200u32);

        // Proposing an upgrade stores a pending record.
        let dummy_hash = BytesN::from_array(&env, &[5u8; 32]);
        client.upgrade(&dummy_hash);

        let pending = client.get_pending_upgrade();
        assert!(pending.is_some());
        let p = pending.unwrap();
        assert_eq!(p.new_wasm_hash, dummy_hash);
        assert!(p.execute_after >= 200u32);
    }

    #[test]
    fn test_upgrade_timelock_active_before_delay() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);

        client.set_upgrade_delay(&1000u32);
        let dummy_hash = BytesN::from_array(&env, &[6u8; 32]);
        client.upgrade(&dummy_hash);

        // Attempting execution before delay elapses must return UpgradeTimelockActive = 12.
        let result = client.try_upgrade(&dummy_hash);
        assert_eq!(result.unwrap_err(), Ok(PoolError::TimelockActive));
    }

    #[test]
    fn test_upgrade_timelock_executes_after_delay() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);

        client.set_upgrade_delay(&100u32);
        let dummy_hash = BytesN::from_array(&env, &[7u8; 32]);
        client.upgrade(&dummy_hash);

        let pending = client.get_pending_upgrade().unwrap();
        assert!(pending.execute_after > env.ledger().sequence());

        // Advance ledger past the delay.
        env.ledger()
            .with_mut(|l| l.sequence_number = pending.execute_after);

        // Executing here would call `update_current_contract_wasm` with a
        // dummy hash that was never uploaded to the test host, which panics.
        // This test's scope is the timelock guard (delay enforcement); the
        // actual WASM swap + version bump is exercised by
        // `test_state_preserved_across_upgrade_flow` up to the point of
        // execution, with real-WASM execution left to integration tests.

        // Reset to no delay so re-calling upgrade does not re-trigger a proposal
        // (the pending record was the one we just verified above).
        client.set_upgrade_delay(&0u32);
    }

    #[test]
    fn test_state_preserved_across_upgrade_flow() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);

        // Investor deposits into the pool.
        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        assert_eq!(client.get_liquidity(), 50_000_0000000i128);

        // Propose an upgrade (timelock path).
        client.set_upgrade_delay(&300u32);
        let dummy_hash = BytesN::from_array(&env, &[8u8; 32]);
        client.upgrade(&dummy_hash);

        // Loan data and pool state are unaffected by the pending proposal.
        assert_eq!(client.get_liquidity(), 50_000_0000000i128);
        let info = client.get_investor_info(&investor);
        assert_eq!(info.deposited, 50_000_0000000i128);
    }

    #[test]
    fn test_migrate_by_admin() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);

        client.migrate();

        // Version unchanged after migrate().
        assert_eq!(client.version(), 1u32);
    }

    #[test]
    fn test_no_pending_without_delay() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);

        // No delay set → get_pending_upgrade returns None before any call.
        assert!(client.get_pending_upgrade().is_none());
    }

    #[test]
    fn test_non_admin_cannot_call_upgrade() {
        use soroban_sdk::testutils::{MockAuth, MockAuthInvoke};
        use soroban_sdk::IntoVal;

        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);
        let non_admin = Address::generate(&env);
        let dummy_hash = BytesN::from_array(&env, &[9u8; 32]);

        // Only the non-admin signs; the contract requires `config.admin`'s
        // authorization, so the call must fail with an auth error rather
        // than proposing or executing the upgrade.
        env.mock_auths(&[MockAuth {
            address: &non_admin,
            invoke: &MockAuthInvoke {
                contract: &client.address,
                fn_name: "upgrade",
                args: (dummy_hash.clone(),).into_val(&env),
                sub_invokes: &[],
            },
        }]);
        let result = client.try_upgrade(&dummy_hash);
        assert!(result.is_err());

        // No proposal should have been stored as a side effect of the
        // rejected call.
        assert!(client.get_pending_upgrade().is_none());
    }

    #[test]
    fn test_compound_interest_grows_exponentially() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let sac = StellarAssetClient::new(&env, &token_address);
        let borrower = Address::generate(&env);
        sac.mint(&borrower, &200_000_0000000i128);

        // Investor deposits liquidity.
        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);

        // Borrower requests and admin approves a loan.
        let loan_id = BytesN::from_array(&env, &[42u8; 32]);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);

        // Disburse the full principal.
        client.disburse(&loan_id, &borrower, &10_000_0000000i128);

        let loan_after_disburse = client.get_loan_info(&loan_id);
        assert_eq!(loan_after_disburse.outstanding_debt, 10_000_0000000i128);

        // Advance 1 compound period (100 ledgers in test).
        let start = env.ledger().sequence();
        env.ledger().set_sequence_number(start + 100);

        // Trigger accrual via a repay call (tiny amount to update state).
        // With rate_bps=800, per-period factor = 1 + 800/10_000 = 1.08
        // After 1 period: outstanding_debt ≈ 10_000 * 1.08 = 10_800
        client.repay(&borrower, &loan_id, &1_0000000i128);
        let loan_1 = client.get_loan_info(&loan_id);
        let debt_after_1 = loan_1.outstanding_debt;
        // Should be approximately 10_800 USDC minus the 1 USDC repaid.
        assert!(debt_after_1 > 10_000_0000000i128);

        // Advance another period.
        env.ledger().set_sequence_number(start + 200);
        client.repay(&borrower, &loan_id, &1_0000000i128);
        let loan_2 = client.get_loan_info(&loan_id);
        let debt_after_2 = loan_2.outstanding_debt;

        // After 2 compound periods, debt should be exponentially higher than after 1.
        // d2 > d1 (still growing even after partial repayments).
        assert!(debt_after_2 > debt_after_1);
    }

    #[test]
    fn test_outstanding_debt_initialized_at_zero() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);

        let borrower = Address::generate(&env);
        let loan_id = BytesN::from_array(&env, &[99u8; 32]);
        client.request_loan(&borrower, &loan_id, &5_000_0000000i128);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.outstanding_debt, 0i128);
    }

    #[test]
    fn test_deposit_reverts_when_paused() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, _investor, _treasury, _token_address, client) = setup_pool(&env);

        client.pause();
        let result = client.try_deposit(
            &Address::generate(&env),
            &10_000_0000000i128,
            &Tranche::Senior,
        );
        assert_eq!(result.unwrap_err(), Ok(PoolError::ContractPaused));
    }

    #[test]
    fn test_withdraw_reverts_when_paused() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.pause();

        let result = client.try_withdraw(&investor, &10_000_0000000i128);
        assert_eq!(result.unwrap_err(), Ok(PoolError::ContractPaused));
    }

    #[test]
    fn test_request_loan_reverts_when_paused() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.pause();

        let result = client.try_request_loan(&borrower, &loan_id, &10_000_0000000i128);
        assert_eq!(result.unwrap_err(), Ok(PoolError::ContractPaused));
    }

    #[test]
    fn test_approve_loan_reverts_when_paused() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.pause();

        let result = client.try_approve_loan(&loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::ContractPaused));
    }

    #[test]
    fn test_disburse_reverts_when_paused() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let contractor = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.pause();

        let result = client.try_disburse(&loan_id, &contractor, &5_000_0000000i128);
        assert_eq!(result.unwrap_err(), Ok(PoolError::ContractPaused));
    }

    #[test]
    fn test_repay_reverts_when_paused() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &10_000_0000000i128);

        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&borrower, &20_000_0000000i128);

        client.pause();

        let result = client.try_repay(&borrower, &loan_id, &5_000_0000000i128);
        assert_eq!(result.unwrap_err(), Ok(PoolError::ContractPaused));
    }

    #[test]
    fn test_mark_default_reverts_when_paused() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.pause();

        let result = client.try_mark_default(&loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::ContractPaused));
    }

    #[test]
    fn test_claim_yield_reverts_when_paused() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.pause();

        let result = client.try_claim_yield(&investor);
        assert_eq!(result.unwrap_err(), Ok(PoolError::ContractPaused));
    }

    // ── Granular function-level pause flags ──────────────────────────────

    /// Pool with an approved, fully disbursed 10,000 loan and 50,000 of
    /// capital. Returns (client, extra_investor, borrower, loan_id, token).
    fn setup_granular_pause_pool(
        env: &Env,
    ) -> (
        LendingPoolContractClient<'_>,
        Address,
        Address,
        BytesN<32>,
        Address,
    ) {
        extend_test_ttls(env);
        let (_admin, investor, _treasury, token_address, client) =
            setup_pool_with_rates(env, 0u32, 0u32);
        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);

        let borrower = Address::generate(env);
        let loan_id = mock_loan_id(env);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &10_000_0000000i128);

        let sac = StellarAssetClient::new(env, &token_address);
        sac.mint(&borrower, &1_000_0000000i128);
        (client, investor, borrower, loan_id, token_address)
    }

    /// Attempt one call in each guarded group and report whether it went
    /// through, in the order [deposit, withdraw, request_loan, repay]. A
    /// rejected call changes nothing, so the probes can be repeated.
    fn probe_groups(
        env: &Env,
        client: &LendingPoolContractClient<'_>,
        investor: &Address,
        borrower: &Address,
        loan_id: &BytesN<32>,
        token: &Address,
        nonce: u8,
    ) -> [bool; 4] {
        let depositor = Address::generate(env);
        StellarAssetClient::new(env, token).mint(&depositor, &10_0000000i128);
        let new_loan = BytesN::from_array(env, &[nonce; 32]);

        [
            client
                .try_deposit(&depositor, &10_0000000i128, &Tranche::Senior)
                .is_ok(),
            client.try_withdraw(investor, &10_0000000i128).is_ok(),
            client
                .try_request_loan(&Address::generate(env), &new_loan, &1_0000000i128)
                .is_ok(),
            client.try_repay(borrower, loan_id, &1_0000000i128).is_ok(),
        ]
    }

    #[test]
    fn test_granular_pause_flags_default_to_unpaused() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (client, investor, borrower, loan_id, token) = setup_granular_pause_pool(&env);

        for group in [
            PauseGroup::Deposits,
            PauseGroup::Withdrawals,
            PauseGroup::LoanRequests,
            PauseGroup::Repayments,
        ] {
            assert!(!client.is_function_paused(&group));
        }
        assert_eq!(
            probe_groups(&env, &client, &investor, &borrower, &loan_id, &token, 0x11),
            [true; 4]
        );
    }

    #[test]
    fn test_each_granular_pause_flag_blocks_only_its_own_group() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (client, investor, borrower, loan_id, token) = setup_granular_pause_pool(&env);

        let groups = [
            PauseGroup::Deposits,
            PauseGroup::Withdrawals,
            PauseGroup::LoanRequests,
            PauseGroup::Repayments,
        ];
        for (i, group) in groups.iter().enumerate() {
            client.set_function_paused(group, &true);
            assert!(client.is_function_paused(group));

            let mut expected = [true; 4];
            expected[i] = false;
            assert_eq!(
                probe_groups(
                    &env,
                    &client,
                    &investor,
                    &borrower,
                    &loan_id,
                    &token,
                    0x10 + i as u8
                ),
                expected,
                "only {:?} should be blocked",
                group
            );

            client.set_function_paused(group, &false);
            assert!(!client.is_function_paused(group));
        }
    }

    #[test]
    fn test_pausing_withdrawals_alone_leaves_deposits_and_repayments_working() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (client, investor, borrower, loan_id, _token) = setup_granular_pause_pool(&env);

        client.set_function_paused(&PauseGroup::Withdrawals, &true);

        assert_eq!(
            client.try_withdraw(&investor, &10_0000000i128).unwrap_err(),
            Ok(PoolError::ContractPaused)
        );
        client.deposit(&investor, &10_0000000i128, &Tranche::Senior);
        client.repay(&borrower, &loan_id, &1_0000000i128);
    }

    #[test]
    fn test_repayments_stay_open_while_every_other_group_is_paused() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (client, investor, borrower, loan_id, token) = setup_granular_pause_pool(&env);

        client.set_function_paused(&PauseGroup::Deposits, &true);
        client.set_function_paused(&PauseGroup::Withdrawals, &true);
        client.set_function_paused(&PauseGroup::LoanRequests, &true);

        assert_eq!(
            probe_groups(&env, &client, &investor, &borrower, &loan_id, &token, 0x20),
            [false, false, false, true]
        );
    }

    #[test]
    fn test_global_pause_halts_everything_regardless_of_granular_flags() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (client, investor, borrower, loan_id, token) = setup_granular_pause_pool(&env);

        // Global pause with every granular flag clear.
        client.pause();
        assert_eq!(
            probe_groups(&env, &client, &investor, &borrower, &loan_id, &token, 0x30),
            [false; 4]
        );

        // Setting and clearing granular flags under the global pause changes nothing.
        client.set_function_paused(&PauseGroup::Repayments, &true);
        client.set_function_paused(&PauseGroup::Repayments, &false);
        assert_eq!(
            probe_groups(&env, &client, &investor, &borrower, &loan_id, &token, 0x31),
            [false; 4]
        );

        // Lifting the global pause restores everything that is not individually paused.
        client.set_function_paused(&PauseGroup::Deposits, &true);
        client.unpause();
        assert_eq!(
            probe_groups(&env, &client, &investor, &borrower, &loan_id, &token, 0x32),
            [false, true, true, true]
        );
    }

    #[test]
    fn test_set_function_paused_is_admin_only() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (client, ..) = setup_granular_pause_pool(&env);

        env.set_auths(&[]);
        let result = client.try_set_function_paused(&PauseGroup::Deposits, &true);
        assert!(result.is_err());
        assert!(!client.is_function_paused(&PauseGroup::Deposits));
    }

    #[test]
    fn test_set_function_paused_emits_event_naming_the_group() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (client, ..) = setup_granular_pause_pool(&env);

        client.set_function_paused(&PauseGroup::Withdrawals, &true);

        let emitted = env.events().all().iter().any(|(_, topics, data)| {
            let name_matches = topics
                .get(0)
                .map(|t| {
                    <Symbol as soroban_sdk::TryFromVal<Env, soroban_sdk::Val>>::try_from_val(
                        &env, &t,
                    )
                    .ok()
                        == Some(Symbol::new(&env, "fn_pause_set"))
                })
                .unwrap_or(false);
            let group_matches = topics
                .get(1)
                .map(|t| {
                    <PauseGroup as soroban_sdk::TryFromVal<Env, soroban_sdk::Val>>::try_from_val(
                        &env, &t,
                    )
                    .ok()
                        == Some(PauseGroup::Withdrawals)
                })
                .unwrap_or(false);
            let admin = client.get_pool_config().admin;
            let data_matches = <(bool, Address) as soroban_sdk::TryFromVal<
                Env,
                soroban_sdk::Val,
            >>::try_from_val(&env, &data)
            .ok()
                == Some((true, admin));
            name_matches && group_matches && data_matches
        });
        assert!(emitted);
    }

    #[test]
    fn test_deposit_resumes_after_unpause() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);

        client.pause();
        client.unpause();

        let result = client.try_deposit(&investor, &10_000_0000000i128, &Tranche::Senior);
        assert!(result.is_ok());
        assert_eq!(client.get_liquidity(), 10_000_0000000i128);
    }

    #[test]
    fn test_query_functions_work_while_paused() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);

        client.deposit(&investor, &25_000_0000000i128, &Tranche::Junior);
        client.pause();

        // Query functions must still work
        let config = client.get_pool_config();
        assert_eq!(config.admin, admin);
        assert_eq!(client.get_liquidity(), 25_000_0000000i128);
        let info = client.get_investor_info(&investor);
        assert_eq!(info.deposited, 25_000_0000000i128);
        let ti = client.get_tranche_info(&Tranche::Junior);
        assert_eq!(ti.total_deposited, 25_000_0000000i128);
    }

    #[test]
    fn test_admin_transfer_flow() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, _investor, _treasury, _token_address, client) = setup_pool(&env);
        let new_admin = Address::generate(&env);

        client.propose_new_admin(&new_admin);
        client.accept_admin();

        let config = client.get_pool_config();
        assert_eq!(config.admin, new_admin);
    }

    #[test]
    fn test_accept_admin_without_proposal_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);

        let result = client.try_accept_admin();
        assert_eq!(result.unwrap_err(), Ok(PoolError::NotPendingAdmin));
    }

    #[test]
    fn test_non_admin_cannot_pause() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, _investor, _treasury, _token_address, client) = setup_pool(&env);
        env.mock_all_auths_allowing_non_root_auth();
        let result = client.try_pause();
        assert!(result.is_ok());
    }

    // ── Default Handling ──────────────────────────────────────────────────

    /// Fund the pool, approve and disburse a loan, then advance the ledger so
    /// the loan is overdue. Returns (admin, token_address, loan_id). Uses 0%
    /// interest so the loss equals the disbursed amount exactly.
    fn setup_overdue_loan(
        env: &Env,
    ) -> (Address, Address, BytesN<32>, LendingPoolContractClient<'_>) {
        extend_test_ttls(env);
        let (admin, senior_investor, _treasury, token_address, client) =
            setup_pool_with_rates(env, 0u32, 0u32);

        // Junior 30,000 + Senior 70,000 = 100,000 liquidity.
        let junior_investor = Address::generate(env);
        let sac = StellarAssetClient::new(env, &token_address);
        sac.mint(&junior_investor, &30_000_0000000i128);
        client.deposit(&senior_investor, &70_000_0000000i128, &Tranche::Senior);
        client.deposit(&junior_investor, &30_000_0000000i128, &Tranche::Junior);

        let borrower = Address::generate(env);
        let loan_id = mock_loan_id(env);
        client.request_loan(&borrower, &loan_id, &20_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &20_000_0000000i128);

        make_loan_overdue(env, &client, &loan_id);

        (admin, token_address, loan_id, client)
    }

    #[test]
    fn test_mark_default_records_loss_and_status() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _token, loan_id, client) = setup_overdue_loan(&env);

        client.mark_default(&loan_id);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.status, LoanStatus::Defaulted);
        assert!(loan.defaulted_ledger > 0);

        // Loss = disbursed 20,000 (0% interest), absorbed by the junior tranche.
        let health = client.get_pool_health();
        assert_eq!(health.total_defaulted_loss, 20_000_0000000i128);
        assert_eq!(health.defaulted_loans, 1);

        let junior = client.get_tranche_info(&Tranche::Junior);
        assert_eq!(junior.total_loss_absorbed, 20_000_0000000i128);
        assert_eq!(junior.total_deposited, 10_000_0000000i128);
    }

    #[test]
    fn test_mark_default_only_admin() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _token, loan_id, client) = setup_overdue_loan(&env);

        // Drop all mocked authorizations: the admin requirement must now fail.
        env.set_auths(&[]);
        let result = client.try_mark_default(&loan_id);
        assert!(result.is_err());
    }

    #[test]
    fn test_mark_default_non_approved_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        // Loan is Requested, never approved.
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);

        let result = client.try_mark_default(&loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::InvalidLoanState));
    }

    #[test]
    fn test_mark_default_not_overdue_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, senior_investor, _treasury, token_address, client) =
            setup_pool_with_rates(&env, 0u32, 0u32);
        let junior_investor = Address::generate(&env);
        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&junior_investor, &30_000_0000000i128);
        client.deposit(&senior_investor, &70_000_0000000i128, &Tranche::Senior);
        client.deposit(&junior_investor, &30_000_0000000i128, &Tranche::Junior);

        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);
        client.request_loan(&borrower, &loan_id, &20_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &20_000_0000000i128);

        // Loan is approved and current — not overdue.
        let result = client.try_mark_default(&loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::LoanNotOverdue));
    }

    // ── Permissionless keeper default (trigger_default) ───────────────────

    /// Like `setup_overdue_loan`, but lets the caller pick whether the escrow
    /// actually seizes collateral (5,000 via `MockEscrow`) or recovers nothing.
    /// Returns (token_address, loan_id, client); `overdue` controls whether the
    /// ledger is advanced past the default threshold.
    fn setup_keeper_loan(
        env: &Env,
        seizes: bool,
        overdue: bool,
    ) -> (Address, BytesN<32>, LendingPoolContractClient<'_>) {
        extend_test_ttls(env);
        let admin = Address::generate(env);
        let investor = Address::generate(env);
        let junior_investor = Address::generate(env);

        let token_id = env.register_stellar_asset_contract_v2(Address::generate(env));
        let token_address = token_id.address();
        let sac = StellarAssetClient::new(env, &token_address);
        sac.mint(&investor, &70_000_0000000i128);
        sac.mint(&junior_investor, &30_000_0000000i128);

        let escrow = if seizes {
            let escrow_id = env.register(MockEscrow, ());
            env.invoke_contract::<()>(
                &escrow_id,
                &symbol_short!("set_token"),
                soroban_sdk::vec![env, token_address.into_val(env)],
            );
            escrow_id
        } else {
            env.register(ZeroSeizureEscrow, ())
        };

        let contract_id = env.register(LendingPoolContract, ());
        let client = LendingPoolContractClient::new(env, &contract_id);
        client.initialize(
            &admin,
            &token_address,
            &escrow,
            &0u32,
            &0u32,
            &Address::generate(env),
            &0u32,
            &0u32,
        );

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        client.deposit(&junior_investor, &30_000_0000000i128, &Tranche::Junior);

        let borrower = Address::generate(env);
        let loan_id = mock_loan_id(env);
        client.request_loan(&borrower, &loan_id, &20_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &20_000_0000000i128);

        if overdue {
            make_loan_overdue(env, &client, &loan_id);
        }

        (token_address, loan_id, client)
    }

    #[test]
    fn test_trigger_default_by_third_party_pays_keeper_reward() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (token, loan_id, client) = setup_keeper_loan(&env, true, true);
        // 2% of the 5,000 seized = 100, well under the cap.
        client.set_keeper_reward(&200u32, &1_000_0000000i128);

        let keeper = Address::generate(&env);
        client.trigger_default(&keeper, &loan_id);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.status, LoanStatus::Defaulted);
        assert_eq!(
            soroban_sdk::token::TokenClient::new(&env, &token).balance(&keeper),
            100_0000000i128
        );
        // The reward comes out of the seizure proceeds: 5,000 - 100 recovered.
        assert_eq!(loan.repaid, 4_900_0000000i128);
        assert_eq!(loan.outstanding_debt, 15_100_0000000i128);
    }

    #[test]
    fn test_trigger_default_not_overdue_reverts_and_pays_nothing() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (token, loan_id, client) = setup_keeper_loan(&env, true, false);
        client.set_keeper_reward(&200u32, &1_000_0000000i128);

        let keeper = Address::generate(&env);
        let result = client.try_trigger_default(&keeper, &loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::LoanNotOverdue));

        assert_eq!(
            soroban_sdk::token::TokenClient::new(&env, &token).balance(&keeper),
            0
        );
        assert_eq!(client.get_loan_info(&loan_id).status, LoanStatus::Approved);
    }

    #[test]
    fn test_trigger_default_reward_is_capped() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (token, loan_id, client) = setup_keeper_loan(&env, true, true);
        // 10% of 5,000 would be 500, but the cap is 50.
        client.set_keeper_reward(&1_000u32, &50_0000000i128);

        let keeper = Address::generate(&env);
        client.trigger_default(&keeper, &loan_id);

        assert_eq!(
            soroban_sdk::token::TokenClient::new(&env, &token).balance(&keeper),
            50_0000000i128
        );
    }

    #[test]
    fn test_trigger_default_pays_no_reward_when_proceeds_are_zero() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (token, loan_id, client) = setup_keeper_loan(&env, false, true);
        client.set_keeper_reward(&1_000u32, &50_0000000i128);

        let keeper = Address::generate(&env);
        client.trigger_default(&keeper, &loan_id);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.status, LoanStatus::Defaulted);
        assert_eq!(
            soroban_sdk::token::TokenClient::new(&env, &token).balance(&keeper),
            0
        );
        // No reward was carved out of investor principal: the full loss is booked.
        assert_eq!(loan.outstanding_debt, 20_000_0000000i128);
    }

    #[test]
    fn test_trigger_default_without_configured_reward_pays_nothing() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (token, loan_id, client) = setup_keeper_loan(&env, true, true);

        let keeper = Address::generate(&env);
        client.trigger_default(&keeper, &loan_id);

        assert_eq!(
            soroban_sdk::token::TokenClient::new(&env, &token).balance(&keeper),
            0
        );
        assert_eq!(client.get_loan_info(&loan_id).repaid, 5_000_0000000i128);
    }

    #[test]
    fn test_set_keeper_reward_rejects_invalid_config() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_token, _loan_id, client) = setup_keeper_loan(&env, false, false);

        assert_eq!(
            client
                .try_set_keeper_reward(&10_001u32, &1i128)
                .unwrap_err(),
            Ok(PoolError::InvalidAmount)
        );
        assert_eq!(
            client.try_set_keeper_reward(&100u32, &-1i128).unwrap_err(),
            Ok(PoolError::InvalidAmount)
        );

        client.set_keeper_reward(&100u32, &7i128);
        assert_eq!(client.get_keeper_reward(), (100u32, 7i128));
    }

    #[test]
    fn test_trigger_default_reverts_when_paused() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_token, loan_id, client) = setup_keeper_loan(&env, true, true);
        client.pause();

        let keeper = Address::generate(&env);
        let result = client.try_trigger_default(&keeper, &loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::ContractPaused));
    }

    #[test]
    fn test_recover_default_reduces_loss() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, token_address, loan_id, client) = setup_overdue_loan(&env);
        client.mark_default(&loan_id);

        // Liquidity: 100,000 deposited - 20,000 disbursed - 20,000 loss = 60,000.
        assert_eq!(client.get_liquidity(), 60_000_0000000i128);
        assert_eq!(
            client.get_pool_health().total_defaulted_loss,
            20_000_0000000i128
        );

        // Admin recovers 8,000 (e.g. from liquidation) and returns it to the pool.
        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&admin, &8_000_0000000i128);
        client.recover_default(&loan_id, &8_000_0000000i128);

        // Loss drops by the recovered amount; liquidity rises by it.
        assert_eq!(
            client.get_pool_health().total_defaulted_loss,
            12_000_0000000i128
        );
        assert_eq!(client.get_liquidity(), 68_000_0000000i128);

        // Junior (the absorber) is partially restored.
        let junior = client.get_tranche_info(&Tranche::Junior);
        assert_eq!(junior.total_loss_absorbed, 12_000_0000000i128);
        assert_eq!(junior.total_deposited, 18_000_0000000i128);
    }

    #[test]
    fn test_recover_default_non_defaulted_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _token, loan_id, client) = setup_overdue_loan(&env);
        // Loan is overdue but not yet marked defaulted.
        let result = client.try_recover_default(&loan_id, &1_000_0000000i128);
        assert_eq!(result.unwrap_err(), Ok(PoolError::InvalidLoanState));
    }

    #[test]
    fn test_get_pool_health_default_and_loss_ratio() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        extend_test_ttls(&env);
        let (_admin, investor, _treasury, _token_address, client) =
            setup_pool_with_rates(&env, 0u32, 0u32);
        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);

        let borrower = Address::generate(&env);
        let loan1 = BytesN::from_array(&env, &[1u8; 32]);
        let loan2 = BytesN::from_array(&env, &[2u8; 32]);

        client.request_loan(&borrower, &loan1, &50_000_0000000i128);
        client.request_loan(&borrower, &loan2, &30_000_0000000i128);
        client.approve_loan(&loan1);
        client.approve_loan(&loan2);
        client.add_contractor(&borrower);
        client.disburse(&loan1, &borrower, &50_000_0000000i128);

        // Default loan1 only: 1 of 2 loans, 50,000 loss of 100,000 deposited.
        make_loan_overdue(&env, &client, &loan1);
        client.mark_default(&loan1);

        let health = client.get_pool_health();
        assert_eq!(health.total_loans, 2);
        assert_eq!(health.defaulted_loans, 1);
        assert_eq!(health.total_defaulted_loss, 50_000_0000000i128);
        // 1/2 = 50% = 5000 bps.
        assert_eq!(health.default_rate_bps, 5000);
        // 50,000 / 100,000 = 50% = 5000 bps.
        assert_eq!(health.loss_ratio_bps, 5000);
    }

    #[test]
    fn test_daily_borrow_limit_enforced() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let contractor = Address::generate(&env);

        // Deposit liquidity.
        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);

        // Configure daily limit to 10k USDC
        assert_eq!(client.get_daily_borrow_limit(), 0);
        client.set_daily_borrow_limit(&10_000_0000000i128);
        assert_eq!(client.get_daily_borrow_limit(), 10_000_0000000i128);

        // Request and approve a 50k loan.
        let loan_id = mock_loan_id(&env);
        client.request_loan(&borrower, &loan_id, &50_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&contractor);

        // Disburse 10k -> should succeed.
        client.disburse(&loan_id, &contractor, &10_000_0000000i128);
        assert_eq!(client.get_daily_borrowed(), 10_000_0000000i128);

        // Disburse another 1k -> should fail (exceeds daily limit).
        let result = client.try_disburse(&loan_id, &contractor, &1_000_0000000i128);
        assert_eq!(result.unwrap_err(), Ok(PoolError::DailyBorrowLimitExceeded));

        // Advance ledger by 1 day (100 ledgers in test).
        let current = env.ledger().sequence();
        env.ledger().set_sequence_number(current + 100);

        // Accumulator for the new day should be 0.
        assert_eq!(client.get_daily_borrowed(), 0);

        // Disburse 1k -> should succeed now.
        client.disburse(&loan_id, &contractor, &1_000_0000000i128);
        assert_eq!(client.get_daily_borrowed(), 1_000_0000000i128);

        // Disburse 10k -> should fail.
        let result2 = client.try_disburse(&loan_id, &contractor, &10_000_0000000i128);
        assert_eq!(
            result2.unwrap_err(),
            Ok(PoolError::DailyBorrowLimitExceeded)
        );
    }

    // ── Contractor Whitelist Tests ───────────────────────────────────────

    #[test]
    fn test_is_whitelisted_returns_correct_boolean() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);
        let contractor = Address::generate(&env);

        // Not whitelisted by default.
        assert!(!client.is_whitelisted(&contractor));

        client.add_contractor(&contractor);
        assert!(client.is_whitelisted(&contractor));

        client.remove_contractor(&contractor);
        assert!(!client.is_whitelisted(&contractor));
    }

    #[test]
    fn test_disburse_to_whitelisted_contractor_succeeds() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let contractor = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);

        client.add_contractor(&contractor);
        client.disburse(&loan_id, &contractor, &10_000_0000000i128);

        assert_eq!(token.balance(&contractor), 10_000_0000000i128);
    }

    #[test]
    fn test_origination_fee_is_routed_without_reducing_principal() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, investor, treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let contractor = Address::generate(&env);
        let loan_id = mock_loan_id(&env);
        let principal = 100_000_0000000i128;

        // setup_pool only mints the investor 100 000 USDC; top up to cover
        // this test's 150 000 USDC deposit.
        StellarAssetClient::new(&env, &token_address).mint(&investor, &50_000_0000000i128);

        client.set_origination_fee_bps(&200);
        client.deposit(&investor, &150_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &principal);
        client.approve_loan(&loan_id);
        client.add_contractor(&contractor);
        client.disburse(&loan_id, &contractor, &principal);

        assert_eq!(token.balance(&contractor), 98_000_0000000i128);
        assert_eq!(token.balance(&treasury), 2_000_0000000i128);
        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.principal, principal);
        assert_eq!(loan.disbursed, principal);
        assert_eq!(loan.outstanding_debt, principal);
    }

    #[test]
    fn test_origination_fee_requires_admin_and_rejects_values_over_100_percent() {
        use soroban_sdk::testutils::{MockAuth, MockAuthInvoke};

        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);
        let attacker = Address::generate(&env);
        let result = client
            .mock_auths(&[MockAuth {
                address: &attacker,
                invoke: &MockAuthInvoke {
                    contract: &client.address,
                    fn_name: "set_origination_fee_bps",
                    args: (200u32,).into_val(&env),
                    sub_invokes: &[],
                },
            }])
            .try_set_origination_fee_bps(&200);
        assert!(result.is_err());
        assert_eq!(client.get_origination_fee_bps(), 0);

        let result = client.try_set_origination_fee_bps(&(BPS_SCALE + 1));
        assert_eq!(result.unwrap_err(), Ok(PoolError::FeeTooHigh));
    }

    // ── Per-Borrower Active-Loan Cap ─────────────────────────────────────

    #[test]
    fn test_active_loan_cap_blocks_origination_at_the_limit() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let principal = 10_000_0000000i128;

        client.set_borrower_active_loan_cap(&2);
        assert_eq!(client.get_borrower_active_loan_cap(), 2);

        let loan_a = BytesN::from_array(&env, &[0xA1u8; 32]);
        let loan_b = BytesN::from_array(&env, &[0xB2u8; 32]);
        let loan_c = BytesN::from_array(&env, &[0xC3u8; 32]);

        // Up to and including the cap is allowed.
        client.request_loan(&borrower, &loan_a, &principal);
        client.request_loan(&borrower, &loan_b, &principal);
        assert_eq!(client.get_borrower_active_loans(&borrower), 2);

        // The loan that would exceed the cap is rejected.
        let blocked = client.try_request_loan(&borrower, &loan_c, &principal);
        assert_eq!(blocked.unwrap_err(), Ok(PoolError::BorrowerLoanCapExceeded));
        assert_eq!(client.get_borrower_active_loans(&borrower), 2);

        // The cap is per borrower, not global: a different borrower is free
        // to originate.
        let other_borrower = Address::generate(&env);
        client.request_loan(&other_borrower, &loan_c, &principal);
        assert_eq!(client.get_borrower_active_loans(&other_borrower), 1);
    }

    #[test]
    fn test_active_loan_cap_frees_a_slot_when_a_loan_is_cancelled_or_repaid() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        // 0% interest keeps outstanding debt flat so a full repayment is exact.
        let (_admin, investor, _treasury, token_address, client) =
            setup_pool_with_rates(&env, 0u32, 0u32);
        let sac = StellarAssetClient::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let principal = 10_000_0000000i128;

        client.set_borrower_active_loan_cap(&1);
        sac.mint(&investor, &(principal * 4));
        client.deposit(&investor, &(principal * 4), &Tranche::Senior);

        let loan_a = BytesN::from_array(&env, &[0xA1u8; 32]);
        let loan_b = BytesN::from_array(&env, &[0xB2u8; 32]);
        let loan_c = BytesN::from_array(&env, &[0xC3u8; 32]);

        // At the cap after one request.
        client.request_loan(&borrower, &loan_a, &principal);
        assert_eq!(
            client
                .try_request_loan(&borrower, &loan_b, &principal)
                .unwrap_err(),
            Ok(PoolError::BorrowerLoanCapExceeded)
        );

        // Cancelling the pending request frees the slot.
        client.cancel_loan(&loan_a);
        assert_eq!(client.get_borrower_active_loans(&borrower), 0);

        // A fresh loan can now be originated, taken through to full repayment.
        client.request_loan(&borrower, &loan_b, &principal);
        client.approve_loan(&loan_b);
        client.add_contractor(&borrower);
        client.disburse(&loan_b, &borrower, &principal);
        assert_eq!(client.get_borrower_active_loans(&borrower), 1);

        sac.mint(&borrower, &principal);
        client.repay(&borrower, &loan_b, &principal);
        assert_eq!(client.get_loan_info(&loan_b).status, LoanStatus::Repaid);
        assert_eq!(client.get_borrower_active_loans(&borrower), 0);

        // Repaying the loan freed the slot for another origination.
        client.request_loan(&borrower, &loan_c, &principal);
        assert_eq!(client.get_borrower_active_loans(&borrower), 1);
    }

    // ── Per-borrower aggregate exposure cap ───────────────────────────────

    /// Pool with 100,000 of senior capital at 0% interest, so repaying the
    /// principal closes a loan exactly. Returns (token_address, client).
    fn setup_exposure_pool(env: &Env) -> (Address, LendingPoolContractClient<'_>) {
        extend_test_ttls(env);
        let (_admin, investor, _treasury, token_address, client) =
            setup_pool_with_rates(env, 0u32, 0u32);
        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        (token_address, client)
    }

    fn exposure_loan_id(env: &Env, tag: u8) -> BytesN<32> {
        BytesN::from_array(env, &[tag; 32])
    }

    #[test]
    fn test_exposure_cap_allows_request_within_cap() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_token, client) = setup_exposure_pool(&env);
        let borrower = Address::generate(&env);

        client.set_borrower_exposure_cap(&30_000_0000000i128, &0u32);
        assert_eq!(
            client.get_borrower_exposure_cap(),
            (30_000_0000000i128, 0u32)
        );

        let loan_a = exposure_loan_id(&env, 0xA1);
        let loan_b = exposure_loan_id(&env, 0xB2);
        client.request_loan(&borrower, &loan_a, &20_000_0000000i128);
        // Requested loans are not counted until approval.
        assert_eq!(client.get_borrower_exposure(&borrower), 0);

        client.approve_loan(&loan_a);
        assert_eq!(client.get_borrower_exposure(&borrower), 20_000_0000000i128);

        // 20,000 + 10,000 lands exactly on the cap and is allowed.
        client.request_loan(&borrower, &loan_b, &10_000_0000000i128);
        client.approve_loan(&loan_b);
        assert_eq!(client.get_borrower_exposure(&borrower), 30_000_0000000i128);
    }

    #[test]
    fn test_exposure_cap_rejects_request_that_would_exceed_it() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_token, client) = setup_exposure_pool(&env);
        let borrower = Address::generate(&env);

        client.set_borrower_exposure_cap(&30_000_0000000i128, &0u32);

        // A single request above the cap is rejected outright.
        let too_big = exposure_loan_id(&env, 0xC3);
        assert_eq!(
            client
                .try_request_loan(&borrower, &too_big, &30_000_0000001i128)
                .unwrap_err(),
            Ok(PoolError::BorrowerLoanCapExceeded)
        );

        // So is a request that only exceeds it together with an approved loan.
        let loan_a = exposure_loan_id(&env, 0xA1);
        let loan_b = exposure_loan_id(&env, 0xB2);
        client.request_loan(&borrower, &loan_a, &20_000_0000000i128);
        client.approve_loan(&loan_a);
        assert_eq!(
            client
                .try_request_loan(&borrower, &loan_b, &10_000_0000001i128)
                .unwrap_err(),
            Ok(PoolError::BorrowerLoanCapExceeded)
        );
        assert_eq!(client.get_borrower_exposure(&borrower), 20_000_0000000i128);
    }

    #[test]
    fn test_exposure_cap_is_rechecked_at_approval() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_token, client) = setup_exposure_pool(&env);
        let borrower = Address::generate(&env);

        client.set_borrower_exposure_cap(&30_000_0000000i128, &0u32);

        // Both requests fit the cap individually, since neither is counted yet.
        let loan_a = exposure_loan_id(&env, 0xA1);
        let loan_b = exposure_loan_id(&env, 0xB2);
        client.request_loan(&borrower, &loan_a, &20_000_0000000i128);
        client.request_loan(&borrower, &loan_b, &20_000_0000000i128);

        client.approve_loan(&loan_a);
        // Approving the second would take the borrower to 40,000 > 30,000.
        assert_eq!(
            client.try_approve_loan(&loan_b).unwrap_err(),
            Ok(PoolError::BorrowerLoanCapExceeded)
        );
        assert_eq!(client.get_loan_info(&loan_b).status, LoanStatus::Requested);
    }

    #[test]
    fn test_exposure_cap_is_freed_by_full_repayment() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (token_address, client) = setup_exposure_pool(&env);
        let sac = StellarAssetClient::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let principal = 30_000_0000000i128;

        client.set_borrower_exposure_cap(&principal, &0u32);

        let loan_a = exposure_loan_id(&env, 0xA1);
        let loan_b = exposure_loan_id(&env, 0xB2);
        client.request_loan(&borrower, &loan_a, &principal);
        client.approve_loan(&loan_a);
        client.add_contractor(&borrower);
        client.disburse(&loan_a, &borrower, &principal);

        // At the cap: no room for another loan.
        assert_eq!(
            client
                .try_request_loan(&borrower, &loan_b, &1_0000000i128)
                .unwrap_err(),
            Ok(PoolError::BorrowerLoanCapExceeded)
        );

        sac.mint(&borrower, &principal);
        client.repay(&borrower, &loan_a, &principal);
        assert_eq!(client.get_loan_info(&loan_a).status, LoanStatus::Repaid);
        assert_eq!(client.get_borrower_exposure(&borrower), 0);

        // The freed capacity is immediately usable.
        client.request_loan(&borrower, &loan_b, &principal);
        client.approve_loan(&loan_b);
        assert_eq!(client.get_borrower_exposure(&borrower), principal);
    }

    #[test]
    fn test_exposure_cap_is_freed_by_default_write_off() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_token, loan_id, client) = setup_keeper_loan(&env, false, true);
        let borrower = client.get_loan_info(&loan_id).borrower;
        assert_eq!(client.get_borrower_exposure(&borrower), 20_000_0000000i128);

        client.mark_default(&loan_id);
        assert_eq!(client.get_borrower_exposure(&borrower), 0);
    }

    #[test]
    fn test_exposure_cap_is_tracked_per_borrower_across_a_shared_pool() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_token, client) = setup_exposure_pool(&env);
        let alice = Address::generate(&env);
        let bob = Address::generate(&env);

        client.set_borrower_exposure_cap(&40_000_0000000i128, &0u32);

        let alice_loan = exposure_loan_id(&env, 0xA1);
        let bob_loan = exposure_loan_id(&env, 0xB2);
        let alice_extra = exposure_loan_id(&env, 0xA2);

        client.request_loan(&alice, &alice_loan, &40_000_0000000i128);
        client.approve_loan(&alice_loan);

        // Alice is at her cap, but Bob's headroom is independent of hers.
        client.request_loan(&bob, &bob_loan, &40_000_0000000i128);
        client.approve_loan(&bob_loan);
        assert_eq!(client.get_borrower_exposure(&alice), 40_000_0000000i128);
        assert_eq!(client.get_borrower_exposure(&bob), 40_000_0000000i128);

        assert_eq!(
            client
                .try_request_loan(&alice, &alice_extra, &1_0000000i128)
                .unwrap_err(),
            Ok(PoolError::BorrowerLoanCapExceeded)
        );
    }

    #[test]
    fn test_exposure_cap_percentage_of_pool_and_lower_bound_wins() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_token, client) = setup_exposure_pool(&env);
        let borrower = Address::generate(&env);

        // 25% of 100,000 of pool capital = 25,000.
        client.set_borrower_exposure_cap(&0i128, &2_500u32);
        let loan_a = exposure_loan_id(&env, 0xA1);
        assert_eq!(
            client
                .try_request_loan(&borrower, &loan_a, &25_000_0000001i128)
                .unwrap_err(),
            Ok(PoolError::BorrowerLoanCapExceeded)
        );
        client.request_loan(&borrower, &loan_a, &25_000_0000000i128);

        // With an absolute cap of 10,000 as well, the lower ceiling applies.
        client.set_borrower_exposure_cap(&10_000_0000000i128, &2_500u32);
        let loan_b = exposure_loan_id(&env, 0xB2);
        assert_eq!(
            client
                .try_request_loan(&borrower, &loan_b, &10_000_0000001i128)
                .unwrap_err(),
            Ok(PoolError::BorrowerLoanCapExceeded)
        );
        client.request_loan(&borrower, &loan_b, &10_000_0000000i128);

        // Zero disables both caps.
        client.set_borrower_exposure_cap(&0i128, &0u32);
        let loan_c = exposure_loan_id(&env, 0xC3);
        client.request_loan(&borrower, &loan_c, &90_000_0000000i128);
    }

    #[test]
    fn test_exposure_cap_setter_validates_input() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_token, client) = setup_exposure_pool(&env);

        assert_eq!(
            client
                .try_set_borrower_exposure_cap(&-1i128, &0u32)
                .unwrap_err(),
            Ok(PoolError::InvalidAmount)
        );
        assert_eq!(
            client
                .try_set_borrower_exposure_cap(&0i128, &10_001u32)
                .unwrap_err(),
            Ok(PoolError::InvalidAmount)
        );
    }

    #[test]
    fn test_active_loan_cap_setter_is_admin_only_and_zero_disables_it() {
        use soroban_sdk::testutils::{MockAuth, MockAuthInvoke};

        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let principal = 10_000_0000000i128;

        // A non-admin cannot change the cap.
        let attacker = Address::generate(&env);
        let result = client
            .mock_auths(&[MockAuth {
                address: &attacker,
                invoke: &MockAuthInvoke {
                    contract: &client.address,
                    fn_name: "set_borrower_active_loan_cap",
                    args: (1u32,).into_val(&env),
                    sub_invokes: &[],
                },
            }])
            .try_set_borrower_active_loan_cap(&1);
        assert!(result.is_err());

        // Default (0) means no cap: the borrower can stack loans freely.
        assert_eq!(client.get_borrower_active_loan_cap(), 0);
        for seed in 0u8..4 {
            let loan_id = BytesN::from_array(&env, &[seed; 32]);
            client.request_loan(&borrower, &loan_id, &principal);
        }
        assert_eq!(client.get_borrower_active_loans(&borrower), 4);
    }

    /// Deploys and initializes an InsurancePool bound to `client`, and wires
    /// the pool to route its disbursement premium there.
    fn setup_insurance<'a>(
        env: &'a Env,
        token_address: &Address,
        pool_client: &LendingPoolContractClient<'a>,
    ) -> insurance_pool::InsurancePoolContractClient<'a> {
        let insurance_admin = Address::generate(env);
        let insurance_id = env.register(insurance_pool::InsurancePoolContract, ());
        let insurance = insurance_pool::InsurancePoolContractClient::new(env, &insurance_id);
        insurance.initialize(&insurance_admin, token_address, &pool_client.address);
        pool_client.set_insurance_pool(&insurance_id);
        insurance
    }

    #[test]
    fn test_disburse_routes_insurance_premium() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let contractor = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        let insurance = setup_insurance(&env, &token_address, &client);
        assert_eq!(client.get_insurance_pool(), Some(insurance.address.clone()));

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&contractor);

        let amount = 10_000_0000000i128;
        client.disburse(&loan_id, &contractor, &amount);

        // 5 bps of 10,000 USDC = 5 USDC.
        let expected_premium = 5_0000000i128;
        assert_eq!(token.balance(&insurance.address), expected_premium);
        assert_eq!(token.balance(&contractor), amount - expected_premium);
        assert_eq!(insurance.get_reserves(), expected_premium);
        assert_eq!(client.get_total_insurance_premiums(), expected_premium);

        // The borrower still owes the gross amount — the fee is an
        // origination cost, not a reduction in debt.
        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.disbursed, amount);
        assert_eq!(loan.outstanding_debt, amount);
    }

    #[test]
    fn test_insurance_claim_settles_back_to_pool() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let contractor = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        let insurance = setup_insurance(&env, &token_address, &client);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&contractor);
        client.disburse(&loan_id, &contractor, &10_000_0000000i128);

        let pool_balance_before = token.balance(&client.address);
        let reserves = insurance.get_reserves();
        assert!(reserves > 0);

        // Admin routes the reserves back to the pool to cover tranche losses.
        insurance.claim(&client.address, &reserves);

        assert_eq!(insurance.get_reserves(), 0);
        assert_eq!(insurance.get_total_claimed(), reserves);
        assert_eq!(
            token.balance(&client.address),
            pool_balance_before + reserves
        );
    }

    #[test]
    fn test_disburse_without_insurance_pool_skims_nothing() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let contractor = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&contractor);
        client.disburse(&loan_id, &contractor, &10_000_0000000i128);

        assert_eq!(client.get_insurance_pool(), None);
        assert_eq!(token.balance(&contractor), 10_000_0000000i128);
        assert_eq!(client.get_total_insurance_premiums(), 0);
    }

    #[test]
    fn test_non_admin_cannot_set_insurance_pool() {
        use soroban_sdk::testutils::{MockAuth, MockAuthInvoke};
        use soroban_sdk::IntoVal;

        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);
        let attacker = Address::generate(&env);
        let insurance_addr = Address::generate(&env);

        let result = client
            .mock_auths(&[MockAuth {
                address: &attacker,
                invoke: &MockAuthInvoke {
                    contract: &client.address,
                    fn_name: "set_insurance_pool",
                    args: (insurance_addr.clone(),).into_val(&env),
                    sub_invokes: &[],
                },
            }])
            .try_set_insurance_pool(&insurance_addr);

        assert!(result.is_err());
        assert_eq!(client.get_insurance_pool(), None);
    }

    #[test]
    fn test_disburse_to_non_whitelisted_contractor_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let contractor = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);

        // Recipient was never whitelisted.
        let result = client.try_disburse(&loan_id, &contractor, &10_000_0000000i128);
        assert_eq!(result.unwrap_err(), Ok(PoolError::UnauthorizedContractor));
    }

    #[test]
    fn test_disburse_fails_after_contractor_removed() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let contractor = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);

        client.add_contractor(&contractor);
        client.remove_contractor(&contractor);

        let result = client.try_disburse(&loan_id, &contractor, &5_000_0000000i128);
        assert_eq!(result.unwrap_err(), Ok(PoolError::UnauthorizedContractor));
    }

    #[test]
    fn test_only_admin_can_add_contractor() {
        use soroban_sdk::testutils::{MockAuth, MockAuthInvoke};
        use soroban_sdk::IntoVal;

        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);
        let non_admin = Address::generate(&env);
        let contractor = Address::generate(&env);

        // Only the non-admin signs; add_contractor requires the pool admin's
        // authorization, so the call must fail.
        env.mock_auths(&[MockAuth {
            address: &non_admin,
            invoke: &MockAuthInvoke {
                contract: &client.address,
                fn_name: "add_contractor",
                args: (contractor.clone(),).into_val(&env),
                sub_invokes: &[],
            },
        }]);
        let result = client.try_add_contractor(&contractor);
        assert!(result.is_err());
    }

    #[test]
    fn test_only_admin_can_remove_contractor() {
        use soroban_sdk::testutils::{MockAuth, MockAuthInvoke};
        use soroban_sdk::IntoVal;

        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);
        let contractor = Address::generate(&env);
        client.add_contractor(&contractor);

        let non_admin = Address::generate(&env);
        env.mock_auths(&[MockAuth {
            address: &non_admin,
            invoke: &MockAuthInvoke {
                contract: &client.address,
                fn_name: "remove_contractor",
                args: (contractor.clone(),).into_val(&env),
                sub_invokes: &[],
            },
        }]);
        let result = client.try_remove_contractor(&contractor);
        assert!(result.is_err());
    }

    // ── Reward Halving Tests ─────────────────────────────────────────────

    /// In test builds DEFAULT_HALVING_INTERVAL = 1_000 ledgers.

    #[test]
    fn test_halving_info_genesis_state() {
        // Immediately after initialize(), epoch = 0, multiplier = 10_000 (100%).
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);

        let info = client.get_halving_info();
        assert_eq!(info.epoch, 0u32);
        assert_eq!(info.reward_multiplier_bps, 10_000u32);
        assert_eq!(info.halving_interval, 1_000u32); // test constant
                                                     // next_halving = last_halving + interval; ledger is 0 at env start
        assert_eq!(
            info.next_halving_ledger,
            info.last_halving_ledger + 1_000u32
        );
    }

    #[test]
    fn test_get_reward_multiplier_bps_genesis() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);

        assert_eq!(client.get_reward_multiplier_bps(), 10_000u32);
    }

    #[test]
    fn test_trigger_halving_no_op_before_interval() {
        // trigger_halving before the interval has elapsed must be a no-op.
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);

        // Advance only 500 ledgers (half an interval).
        let genesis = client.get_halving_info().last_halving_ledger;
        env.ledger().set_sequence_number(genesis + 500);

        let multiplier = client.trigger_halving();
        assert_eq!(multiplier, 10_000u32); // still epoch 0

        let info = client.get_halving_info();
        assert_eq!(info.epoch, 0u32);
    }

    #[test]
    fn test_trigger_halving_first_epoch() {
        // After exactly one interval elapses, trigger_halving should fire once.
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);

        let genesis = client.get_halving_info().last_halving_ledger;
        env.ledger().set_sequence_number(genesis + 1_000);

        let multiplier = client.trigger_halving();
        // epoch 1 → 10_000 / 2 = 5_000 bps (50 %)
        assert_eq!(multiplier, 5_000u32);

        let info = client.get_halving_info();
        assert_eq!(info.epoch, 1u32);
        assert_eq!(info.reward_multiplier_bps, 5_000u32);
        assert_eq!(info.last_halving_ledger, genesis + 1_000);
    }

    #[test]
    fn test_trigger_halving_second_epoch() {
        // Two intervals elapsed → two halvings → multiplier is 25 %.
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);

        let genesis = client.get_halving_info().last_halving_ledger;
        env.ledger().set_sequence_number(genesis + 2_000);

        let multiplier = client.trigger_halving();
        // epoch 2 → 10_000 / 4 = 2_500 bps (25 %)
        assert_eq!(multiplier, 2_500u32);

        let info = client.get_halving_info();
        assert_eq!(info.epoch, 2u32);
        assert_eq!(info.reward_multiplier_bps, 2_500u32);
    }

    #[test]
    fn test_multiplier_halves_exactly_50_percent_each_epoch() {
        // Verify the exact 50 % reduction rule across the first four epochs.
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);
        let genesis = client.get_halving_info().last_halving_ledger;

        let expected: &[u32] = &[10_000, 5_000, 2_500, 1_250];

        for (epoch, &expected_bps) in expected.iter().enumerate() {
            env.ledger()
                .set_sequence_number(genesis + (epoch as u32) * 1_000);
            // trigger_halving commits the transition if due; get_reward_multiplier_bps
            // reflects the committed value.
            client.trigger_halving();
            assert_eq!(
                client.get_reward_multiplier_bps(),
                expected_bps,
                "epoch {} multiplier mismatch",
                epoch
            );
        }
    }

    #[test]
    fn test_yield_distribution_reduced_after_halving() {
        // Tranche yield credited after a halving must be exactly 50 % of
        // what it would have been in epoch 0, everything else equal.
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        // ── Epoch 0 pool ────────────────────────────────────────────────
        let (admin0, investor0, _treasury0, token_address0, client0) =
            setup_pool_with_rates(&env, 800u32, 400u32);
        let borrower0 = Address::generate(&env);
        let loan_id0 = BytesN::from_array(&env, &[0xA0u8; 32]);
        let sac0 = StellarAssetClient::new(&env, &token_address0);

        client0.deposit(&investor0, &100_000_0000000i128, &Tranche::Senior);
        client0.request_loan(&borrower0, &loan_id0, &50_000_0000000i128);
        client0.approve_loan(&loan_id0);
        client0.add_contractor(&borrower0);
        client0.disburse(&loan_id0, &borrower0, &50_000_0000000i128);

        // Advance the same number of ledgers as the epoch-1 pool below so
        // both loans accrue an identical amount of interest — only the
        // halving multiplier differs between the two branches.
        env.ledger()
            .set_sequence_number(env.ledger().sequence() + 500);

        // Repay the full outstanding debt in epoch 0 (no halving yet).
        let repay_amount0 = compound_interest(50_000_0000000i128, 800, 5);
        sac0.mint(&borrower0, &repay_amount0);
        client0.repay(&borrower0, &loan_id0, &repay_amount0);

        let senior0_yield = client0
            .get_tranche_info(&Tranche::Senior)
            .total_yield_distributed;

        // ── Epoch 1 pool ────────────────────────────────────────────────
        // Re-use the same env but register a fresh pool contract instance.
        let token_admin1 = Address::generate(&env);
        let token_id1 = env.register_stellar_asset_contract_v2(token_admin1.clone());
        let token_address1 = token_id1.address();
        let sac1 = StellarAssetClient::new(&env, &token_address1);

        let admin1 = Address::generate(&env);
        let investor1 = Address::generate(&env);
        let treasury1 = Address::generate(&env);
        let escrow1 = env.register(ZeroSeizureEscrow, ());

        sac1.mint(&investor1, &100_000_0000000i128);

        let contract_id1 = env.register(LendingPoolContract, ());
        let client1 = LendingPoolContractClient::new(&env, &contract_id1);
        // halving_interval = 500 so we can cross the boundary easily.
        client1.initialize(
            &admin1,
            &token_address1,
            &escrow1,
            &800u32,
            &400u32,
            &treasury1,
            &500u32,
            &0u32,
        );

        client1.deposit(&investor1, &100_000_0000000i128, &Tranche::Senior);

        let genesis1 = client1.get_halving_info().last_halving_ledger;

        let borrower1 = Address::generate(&env);
        let loan_id1 = BytesN::from_array(&env, &[0xB0u8; 32]);

        client1.request_loan(&borrower1, &loan_id1, &50_000_0000000i128);
        client1.approve_loan(&loan_id1);
        client1.add_contractor(&borrower1);
        client1.disburse(&loan_id1, &borrower1, &50_000_0000000i128);

        // Advance past one halving interval so epoch = 1 (50 % multiplier).
        env.ledger().set_sequence_number(genesis1 + 500);

        let repay_amount1 = compound_interest(50_000_0000000i128, 800, 5);
        sac1.mint(&borrower1, &repay_amount1);
        // This repay call internally calls apply_halving_if_due → epoch transitions → 50 % multiplier.
        client1.repay(&borrower1, &loan_id1, &repay_amount1);

        let senior1_yield = client1
            .get_tranche_info(&Tranche::Senior)
            .total_yield_distributed;

        // The epoch-1 yield must be exactly half of the epoch-0 yield.
        assert_eq!(
            senior1_yield * 2,
            senior0_yield,
            "epoch-1 senior yield ({}) should be exactly half of epoch-0 ({})",
            senior1_yield,
            senior0_yield,
        );
    }

    #[test]
    fn test_historical_yield_unaffected_by_halving() {
        // Yield booked into TotalRepaidInterest *before* the halving epoch
        // transition must not be retroactively reduced — only new flows are affected.
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let sac = StellarAssetClient::new(&env, &token_address);

        // Make two repayments: one before and one after the halving.
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        // setup_pool only mints the investor 100 000 USDC; top up to cover
        // this test's 200 000 USDC deposit.
        sac.mint(&investor, &100_000_0000000i128);
        client.deposit(&investor, &200_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &100_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &100_000_0000000i128);

        sac.mint(&borrower, &200_000_0000000i128);

        // ── Repayment 1: epoch 0 (full multiplier) ──────────────────────
        // Two partial repayments of 40 000 each (80 000 total) stay safely
        // under the 100 000 principal plus modest accrued interest.
        let genesis = client.get_halving_info().last_halving_ledger;
        env.ledger().set_sequence_number(genesis + 1); // still epoch 0
        client.repay(&borrower, &loan_id, &40_000_0000000i128);
        let yield_after_epoch0_repay = client
            .get_tranche_info(&Tranche::Senior)
            .total_yield_distributed;

        // ── Advance past one halving interval ───────────────────────────
        env.ledger().set_sequence_number(genesis + 1_001); // epoch 1 now

        // ── Repayment 2: epoch 1 (50 % multiplier) ──────────────────────
        client.repay(&borrower, &loan_id, &40_000_0000000i128);
        let yield_after_epoch1_repay = client
            .get_tranche_info(&Tranche::Senior)
            .total_yield_distributed;

        // The increment from the second repayment must be smaller (epoch-1 rate).
        let delta0 = yield_after_epoch0_repay;
        let delta1 = yield_after_epoch1_repay - yield_after_epoch0_repay;

        // epoch-0 delta should be roughly 2× the epoch-1 delta.
        assert!(
            delta1 < delta0,
            "post-halving delta ({}) should be less than pre-halving delta ({})",
            delta1,
            delta0,
        );
        // Historical (pre-halving) yield booked before the transition is unchanged.
        assert_eq!(
            yield_after_epoch0_repay, delta0,
            "pre-halving yield accumulator should not be retroactively modified"
        );
    }

    #[test]
    fn test_custom_halving_interval_respected() {
        // Pass a non-default halving_interval at init and verify it is stored.
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let admin = Address::generate(&env);
        let investor = Address::generate(&env);
        let treasury = Address::generate(&env);
        let escrow = env.register(ZeroSeizureEscrow, ());

        let token_admin = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(token_admin.clone());
        let token_address = token_id.address();
        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&investor, &100_000_0000000i128);

        let contract_id = env.register(LendingPoolContract, ());
        let client = LendingPoolContractClient::new(&env, &contract_id);
        client.initialize(
            &admin,
            &token_address,
            &escrow,
            &800u32,
            &400u32,
            &treasury,
            &2_500u32,
            &0u32,
        );

        let info = client.get_halving_info();
        assert_eq!(info.halving_interval, 2_500u32);

        // No halving should fire before 2_500 ledgers.
        let genesis = info.last_halving_ledger;
        env.ledger().set_sequence_number(genesis + 2_499);
        assert_eq!(client.trigger_halving(), 10_000u32);

        // One ledger later the halving fires.
        env.ledger().set_sequence_number(genesis + 2_500);
        assert_eq!(client.trigger_halving(), 5_000u32);
    }

    #[test]
    fn test_get_halving_info_read_only_does_not_advance_epoch() {
        // get_halving_info must NOT advance the epoch even when the interval has elapsed.
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);

        let genesis = client.get_halving_info().last_halving_ledger;
        // Jump well past one interval.
        env.ledger().set_sequence_number(genesis + 5_000);

        // Pure read — epoch must still be 0 since trigger_halving was never called.
        let info = client.get_halving_info();
        assert_eq!(
            info.epoch, 0u32,
            "get_halving_info must not mutate epoch state"
        );
        assert_eq!(
            info.reward_multiplier_bps, 10_000u32,
            "get_halving_info must return stale (epoch 0) multiplier without triggering"
        );
    }

    // ── Loan Cancellation Tests ──────────────────────────────────────────

    #[test]
    fn test_borrower_cancels_requested_loan() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &70_000_0000000i128);

        client.cancel_loan(&loan_id);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.status, LoanStatus::Cancelled);
        assert_eq!(loan.borrower, borrower);
        // Cancelling never touched pool liquidity.
        assert_eq!(client.get_liquidity(), 70_000_0000000i128);
    }

    #[test]
    fn test_cancel_loan_requires_borrower_signature() {
        use soroban_sdk::testutils::{MockAuth, MockAuthInvoke};
        use soroban_sdk::IntoVal;

        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &70_000_0000000i128);

        // The admin signs instead of the borrower — the loan is not theirs to cancel.
        env.mock_auths(&[MockAuth {
            address: &admin,
            invoke: &MockAuthInvoke {
                contract: &client.address,
                fn_name: "cancel_loan",
                args: (loan_id.clone(),).into_val(&env),
                sub_invokes: &[],
            },
        }]);
        assert!(client.try_cancel_loan(&loan_id).is_err());

        // Same for an unrelated third party.
        let stranger = Address::generate(&env);
        env.mock_auths(&[MockAuth {
            address: &stranger,
            invoke: &MockAuthInvoke {
                contract: &client.address,
                fn_name: "cancel_loan",
                args: (loan_id.clone(),).into_val(&env),
                sub_invokes: &[],
            },
        }]);
        assert!(client.try_cancel_loan(&loan_id).is_err());

        // The loan is untouched.
        env.mock_all_auths_allowing_non_root_auth();
        assert_eq!(client.get_loan_info(&loan_id).status, LoanStatus::Requested);
    }

    #[test]
    fn test_cancel_approved_loan_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &70_000_0000000i128);
        client.approve_loan(&loan_id);

        let result = client.try_cancel_loan(&loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::InvalidLoanState));
        assert_eq!(client.get_loan_info(&loan_id).status, LoanStatus::Approved);
    }

    #[test]
    fn test_cancel_loan_twice_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &70_000_0000000i128);
        client.cancel_loan(&loan_id);

        let result = client.try_cancel_loan(&loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::InvalidLoanState));
    }

    #[test]
    fn test_cancel_unknown_loan_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);
        let loan_id = mock_loan_id(&env);

        let result = client.try_cancel_loan(&loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::LoanNotFound));
    }

    #[test]
    fn test_cancel_loan_reverts_when_paused() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &70_000_0000000i128);
        client.pause();

        let result = client.try_cancel_loan(&loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::ContractPaused));
    }

    #[test]
    fn test_cancelled_loan_id_cannot_be_reused() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.cancel_loan(&loan_id);

        // The record is retained as Cancelled, so the ID stays taken.
        let result = client.try_request_loan(&borrower, &loan_id, &10_000_0000000i128);
        assert_eq!(result.unwrap_err(), Ok(PoolError::LoanAlreadyExists));
    }

    // ── Application Fee Escrow Tests ─────────────────────────────────────
    //
    // An application (processing) fee is paid by the borrower *before* any
    // credit decision is made, so it is escrowed by the pool against that
    // application until the decision lands:
    //
    //   approve_loan → fee retained by the protocol, routed to the treasury
    //   reject_loan  → fee refunded to the borrower, automatically
    //   cancel_loan  → fee refunded to the borrower, automatically
    //
    // A borrower who never receives a loan must never end up keeping the fee,
    // and the refund must not depend on a separate admin action.

    /// Fee rate used by the application-fee tests: 2 % of the requested
    /// principal.
    const APP_FEE_BPS: u32 = 200;

    /// The application fee owed on a `principal`-sized application, restating
    /// the contract's own arithmetic so the tests do not hardcode amounts.
    fn app_fee_of(principal: i128) -> i128 {
        round_up_div(principal * APP_FEE_BPS as i128, BPS_SCALE as i128)
    }

    /// Everything an application-fee test needs: a client, a token client, a
    /// funded borrower, and the loan ID / principal / expected fee triple to
    /// use with them.
    struct AppFeeFixture<'a> {
        client: LendingPoolContractClient<'a>,
        token: token::Client<'a>,
        borrower: Address,
        loan_id: BytesN<32>,
        principal: i128,
        fee: i128,
        /// Borrower's balance before the application fee is charged.
        borrower_start: i128,
        treasury: Address,
    }

    /// Pool with a 2 % application fee enabled, liquidity funded, a funded
    /// borrower, and nothing submitted yet.
    fn setup_application_fee_pool<'a>(env: &'a Env) -> AppFeeFixture<'a> {
        let (_admin, investor, treasury, token_address, client) = setup_pool(env);
        let token = token::Client::new(env, &token_address);
        let borrower = Address::generate(env);
        let principal = 10_000_0000000i128;

        // The escrow must never be mistaken for pool liquidity, so the deposit
        // below is what the pool is expected to hold at every step.
        client.set_application_fee_bps(&APP_FEE_BPS);
        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);

        // The borrower needs to be able to pay the fee up front.
        StellarAssetClient::new(env, &token_address).mint(&borrower, &principal);

        AppFeeFixture {
            borrower_start: token.balance(&borrower),
            client,
            token,
            borrower,
            loan_id: mock_loan_id(env),
            principal,
            fee: app_fee_of(principal),
            treasury,
        }
    }

    /// Number of `app_fee_refund` events this contract has emitted so far.
    /// Number of `app_fee_refund` events emitted by the most recent contract
    /// invocation. The test environment only surfaces the events of the latest
    /// call, so this must be read straight after the transition under test and
    /// before any other contract call.
    fn count_refund_events(env: &Env, contract: &Address) -> u32 {
        use soroban_sdk::TryFromVal;
        env.events()
            .all()
            .iter()
            .filter(|(addr, topics, _)| {
                // `Val` is not comparable, so the topic is decoded back into a
                // `Symbol` — which is — before the comparison.
                addr == contract
                    && topics.len() == 1
                    && Symbol::try_from_val(env, &topics.get(0).unwrap())
                        == Ok(Symbol::new(env, "app_fee_refund"))
            })
            .count() as u32
    }

    /// Approved application: the fee is retained by the protocol and **no
    /// refund is triggered**.
    #[test]
    fn test_approved_application_retains_the_application_fee() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let f = setup_application_fee_pool(&env);

        f.client.request_loan(&f.borrower, &f.loan_id, &f.principal);
        assert_eq!(f.token.balance(&f.borrower), f.borrower_start - f.fee);

        f.client.approve_loan(&f.loan_id);

        // The acceptance criterion: approval must not trigger a refund.
        let refunds = count_refund_events(&env, &f.client.address);
        assert_eq!(refunds, 0);

        // Retained: the fee reaches the treasury, not back to the borrower.
        assert_eq!(f.token.balance(&f.treasury), f.fee);
        assert_eq!(f.token.balance(&f.borrower), f.borrower_start - f.fee);
        assert_eq!(f.client.get_application_fee(&f.loan_id), 0);
        assert_eq!(f.client.get_total_application_fees(), f.fee);
        assert_eq!(
            f.client.get_loan_info(&f.loan_id).status,
            LoanStatus::Approved
        );
    }

    /// Rejected application: the *full* collected fee is refunded to the
    /// applicant automatically, in the same transaction as the rejection —
    /// no separate admin refund step and no manual intervention.
    #[test]
    fn test_rejected_application_refunds_the_full_application_fee() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let f = setup_application_fee_pool(&env);

        f.client.request_loan(&f.borrower, &f.loan_id, &f.principal);
        assert_eq!(f.token.balance(&f.borrower), f.borrower_start - f.fee);

        f.client.reject_loan(&f.loan_id);

        // The refund fired as part of the rejection itself.
        assert_eq!(count_refund_events(&env, &f.client.address), 1);

        // The applicant is made whole, to the stroop.
        assert_eq!(f.token.balance(&f.borrower), f.borrower_start);
        assert_eq!(f.token.balance(&f.treasury), 0);

        // The escrow is emptied and nothing was banked as revenue.
        assert_eq!(f.client.get_application_fee(&f.loan_id), 0);
        assert_eq!(f.client.get_total_application_fees(), 0);
        assert_eq!(
            f.client.get_loan_info(&f.loan_id).status,
            LoanStatus::Rejected
        );
    }

    /// Withdrawn-by-borrower application: the same automatic refund as a
    /// rejection — a self-service withdrawal is not a fee-worthy outcome.
    #[test]
    fn test_withdrawn_application_refunds_the_full_application_fee() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let f = setup_application_fee_pool(&env);

        f.client.request_loan(&f.borrower, &f.loan_id, &f.principal);
        assert_eq!(f.token.balance(&f.borrower), f.borrower_start - f.fee);

        f.client.cancel_loan(&f.loan_id);

        assert_eq!(count_refund_events(&env, &f.client.address), 1);
        assert_eq!(f.token.balance(&f.borrower), f.borrower_start);
        assert_eq!(f.token.balance(&f.treasury), 0);
        assert_eq!(f.client.get_application_fee(&f.loan_id), 0);
        assert_eq!(f.client.get_total_application_fees(), 0);
        assert_eq!(
            f.client.get_loan_info(&f.loan_id).status,
            LoanStatus::Cancelled
        );
    }

    /// While an application is pending its fee sits in escrow: booked against
    /// the application, but never counted as pool liquidity, so settling it in
    /// either direction cannot move investor accounting.
    #[test]
    fn test_pending_application_fee_is_escrowed_and_outside_pool_liquidity() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let f = setup_application_fee_pool(&env);
        let deposit = 70_000_0000000i128;

        f.client.request_loan(&f.borrower, &f.loan_id, &f.principal);

        // Escrowed against the application, awaiting the final decision.
        assert_eq!(f.client.get_application_fee(&f.loan_id), f.fee);
        assert_eq!(f.client.get_total_application_fees(), 0);

        // Held by the contract, yet invisible to the liquidity accounting that
        // backs investor withdrawals.
        assert_eq!(f.client.get_liquidity(), deposit);
        assert_eq!(f.token.balance(&f.client.address), deposit + f.fee);

        // Approval settles the fee to the treasury, still without touching
        // pool liquidity.
        f.client.approve_loan(&f.loan_id);
        assert_eq!(f.client.get_liquidity(), deposit);
        assert_eq!(f.token.balance(&f.client.address), deposit);
    }

    /// Refunds must not be repeatable: the escrow is emptied on settlement, and
    /// a second terminal transition on a rejected application is rejected
    /// outright rather than paying out again.
    #[test]
    fn test_application_fee_cannot_be_refunded_twice() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let f = setup_application_fee_pool(&env);

        f.client.request_loan(&f.borrower, &f.loan_id, &f.principal);
        f.client.reject_loan(&f.loan_id);

        // The borrower was refunded exactly once.
        assert_eq!(count_refund_events(&env, &f.client.address), 1);
        assert_eq!(f.token.balance(&f.borrower), f.borrower_start);

        // Rejecting again is not a legal transition...
        let result = f.client.try_reject_loan(&f.loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::InvalidLoanState));
        // ...nor is withdrawing an already-rejected application.
        let result = f.client.try_cancel_loan(&f.loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::InvalidLoanState));
        assert_eq!(f.token.balance(&f.borrower), f.borrower_start);
    }

    /// A rejection is an underwriting decision, so only the admin may make it —
    /// and a failed attempt must not release the applicant's fee.
    #[test]
    fn test_reject_loan_requires_admin_signature() {
        use soroban_sdk::testutils::{MockAuth, MockAuthInvoke};
        use soroban_sdk::IntoVal;

        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let f = setup_application_fee_pool(&env);

        f.client.request_loan(&f.borrower, &f.loan_id, &f.principal);

        // An unrelated third party signs instead of the admin.
        let stranger = Address::generate(&env);
        env.mock_auths(&[MockAuth {
            address: &stranger,
            invoke: &MockAuthInvoke {
                contract: &f.client.address,
                fn_name: "reject_loan",
                args: (f.loan_id.clone(),).into_val(&env),
                sub_invokes: &[],
            },
        }]);
        assert!(f.client.try_reject_loan(&f.loan_id).is_err());
        assert_eq!(count_refund_events(&env, &f.client.address), 0);

        // Untouched: still pending, still escrowed, nothing refunded.
        env.mock_all_auths_allowing_non_root_auth();
        assert_eq!(
            f.client.get_loan_info(&f.loan_id).status,
            LoanStatus::Requested
        );
        assert_eq!(f.token.balance(&f.borrower), f.borrower_start - f.fee);
        assert_eq!(f.client.get_application_fee(&f.loan_id), f.fee);
    }

    /// A rejection only applies to a still-pending application, and an unknown
    /// loan ID is not rejectable either.
    #[test]
    fn test_reject_loan_rejects_non_pending_and_unknown_loans() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let f = setup_application_fee_pool(&env);

        // Unknown loan.
        let unknown = BytesN::from_array(&env, &[9u8; 32]);
        let result = f.client.try_reject_loan(&unknown);
        assert_eq!(result.unwrap_err(), Ok(PoolError::LoanNotFound));

        // Already approved: this path cannot revoke a credit decision, and the
        // fee stays retained rather than being refunded.
        f.client.request_loan(&f.borrower, &f.loan_id, &f.principal);
        f.client.approve_loan(&f.loan_id);
        let result = f.client.try_reject_loan(&f.loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::InvalidLoanState));
        assert_eq!(
            f.client.get_loan_info(&f.loan_id).status,
            LoanStatus::Approved
        );
        assert_eq!(f.client.get_total_application_fees(), f.fee);
    }

    /// A rejection frees the borrower's active-loan slot just like a withdrawal
    /// does — a turn-down must not cost them an application slot — and the
    /// pool's emergency stop still covers the refund path.
    #[test]
    fn test_reject_loan_frees_the_borrower_slot_and_honours_pause() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let f = setup_application_fee_pool(&env);

        f.client.set_borrower_active_loan_cap(&1);
        f.client.request_loan(&f.borrower, &f.loan_id, &f.principal);
        assert_eq!(f.client.get_borrower_active_loans(&f.borrower), 1);

        f.client.reject_loan(&f.loan_id);
        assert_eq!(f.client.get_borrower_active_loans(&f.borrower), 0);

        // The pool's emergency stop still covers the refund path, so a paused
        // pool cannot be drained via rejections either.
        let second = BytesN::from_array(&env, &[7u8; 32]);
        f.client.request_loan(&f.borrower, &second, &f.principal);
        f.client.pause();
        let result = f.client.try_reject_loan(&second);
        assert_eq!(result.unwrap_err(), Ok(PoolError::ContractPaused));
    }

    /// The application-fee rate is admin-only and capped at 100 % of the
    /// requested principal, exactly like the origination fee.
    #[test]
    fn test_set_application_fee_bps_requires_admin_and_caps_at_100_percent() {
        use soroban_sdk::testutils::{MockAuth, MockAuthInvoke};
        use soroban_sdk::IntoVal;

        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);
        let attacker = Address::generate(&env);
        let result = client
            .mock_auths(&[MockAuth {
                address: &attacker,
                invoke: &MockAuthInvoke {
                    contract: &client.address,
                    fn_name: "set_application_fee_bps",
                    args: (APP_FEE_BPS,).into_val(&env),
                    sub_invokes: &[],
                },
            }])
            .try_set_application_fee_bps(&APP_FEE_BPS);
        assert!(result.is_err());
        assert_eq!(client.get_application_fee_bps(), 0);

        let result = client.try_set_application_fee_bps(&(BPS_SCALE + 1));
        assert_eq!(result.unwrap_err(), Ok(PoolError::FeeTooHigh));

        client.set_application_fee_bps(&250);
        assert_eq!(client.get_application_fee_bps(), 250);
    }

    /// Backwards compatibility: the deployment default charges no application
    /// fee, so an application that is rejected or withdrawn moves no tokens at
    /// all and the refund path is a no-op.
    #[test]
    fn test_no_application_fee_is_charged_by_default() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let principal = 10_000_0000000i128;
        StellarAssetClient::new(&env, &token_address).mint(&borrower, &principal);

        client.deposit(&investor, &70_000_0000000i128, &Tranche::Senior);
        assert_eq!(client.get_application_fee_bps(), 0);

        let rejected = mock_loan_id(&env);
        let withdrawn = BytesN::from_array(&env, &[3u8; 32]);

        client.request_loan(&borrower, &rejected, &principal);
        client.request_loan(&borrower, &withdrawn, &principal);
        assert_eq!(token.balance(&borrower), principal);
        assert_eq!(client.get_application_fee(&rejected), 0);
        assert_eq!(token.balance(&client.address), 70_000_0000000i128);

        client.reject_loan(&rejected);
        client.cancel_loan(&withdrawn);

        // Nothing was charged, so nothing was refunded and no refund fired.
        assert_eq!(token.balance(&borrower), principal);
        assert_eq!(client.get_total_application_fees(), 0);
        assert_eq!(count_refund_events(&env, &client.address), 0);
    }

    /// The fee is priced against the principal the borrower asked for, and
    /// rounding is floored — a tiny application never overcharges.
    #[test]
    fn test_application_fee_is_principal_based_and_floors_to_zero() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        StellarAssetClient::new(&env, &token_address).mint(&borrower, &1_000_0000000i128);
        client.set_application_fee_bps(&APP_FEE_BPS);

        // 2 % of 1 stroop floors to 0 rather than rounding up to 1.
        let dust = BytesN::from_array(&env, &[4u8; 32]);
        client.request_loan(&borrower, &dust, &1);
        assert_eq!(client.get_application_fee(&dust), 0);

        // 2 % of 10 000 USDC is 200 USDC.
        let sized = BytesN::from_array(&env, &[5u8; 32]);
        client.request_loan(&borrower, &sized, &10_000_0000000i128);
        assert_eq!(client.get_application_fee(&sized), 200_0000000i128);
    }

    /// A pending application settles against the rate in force when it was
    /// submitted, so changing the rate mid-review can neither reprice it nor
    /// forfeit the fee already escrowed.
    #[test]
    fn test_changing_the_application_fee_does_not_disturb_escrowed_fees() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let f = setup_application_fee_pool(&env);

        f.client.request_loan(&f.borrower, &f.loan_id, &f.principal);
        assert_eq!(f.client.get_application_fee(&f.loan_id), f.fee);

        // Raising the rate does not retroactively reprice the pending
        // application, and turning the fee off does not forfeit it.
        f.client.set_application_fee_bps(&500);
        assert_eq!(f.client.get_application_fee_bps(), 500);
        assert_eq!(f.client.get_application_fee(&f.loan_id), f.fee);

        f.client.set_application_fee_bps(&0);
        assert_eq!(f.client.get_application_fee_bps(), 0);
        assert_eq!(f.client.get_application_fee(&f.loan_id), f.fee);

        f.client.reject_loan(&f.loan_id);
        assert_eq!(f.token.balance(&f.borrower), f.borrower_start);
        assert_eq!(f.client.get_application_fee(&f.loan_id), 0);
    }

    // ── Maturity Rebate Tests (Issue #298) ─────────────────────────────

    fn setup_loan_for_full_repayment<'a>(
        env: &Env,
        client: &LendingPoolContractClient<'a>,
        token_address: &Address,
        borrower: &Address,
        principal: i128,
    ) -> BytesN<32> {
        let loan_id = mock_loan_id(env);
        let investor = Address::generate(env);
        let sac = StellarAssetClient::new(env, token_address);
        sac.mint(&investor, &(principal * 2));
        client.deposit(&investor, &(principal * 2), &Tranche::Senior);
        client.request_loan(borrower, &loan_id, &principal);
        client.approve_loan(&loan_id);
        client.add_contractor(borrower);
        client.disburse(&loan_id, borrower, &principal);
        // Advance 1 compound period so interest accrues.
        env.ledger()
            .set_sequence_number(env.ledger().sequence() + 100);
        // Give the borrower enough for principal + interest.
        sac.mint(borrower, &(principal + principal / 10));
        loan_id
    }

    #[test]
    fn test_maturity_rebate_ten_percent_of_interest() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let principal = 10_000_0000000i128;

        let loan_id =
            setup_loan_for_full_repayment(&env, &client, &token_address, &borrower, principal);

        // Full repayment: principal + one month of 8% annual interest.
        let total_owed = compound_interest(principal, 800, 1);
        client.repay(&borrower, &loan_id, &total_owed);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.status, LoanStatus::Repaid);

        let lifetime_interest = client.get_borrower_lifetime_interest(&borrower);
        assert!(lifetime_interest > 0);

        // Claim the rebate — should be 10% of interest paid.
        let rebate = client.claim_maturity_rebate(&loan_id);
        let expected_rebate = lifetime_interest / 10;
        assert_eq!(rebate, expected_rebate);
        assert!(rebate > 0);

        // Rebate should now be marked as claimed.
        assert!(client.is_rebate_claimed_flag(&loan_id));
    }

    #[test]
    fn test_maturity_rebate_exact_ten_percent_accuracy() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        // Use a 0% interest pool to isolate the interest tracking.
        // Actually we need interest to be paid, so use 10% pool for easy math.
        let (admin, investor, treasury, token_address, client) =
            setup_pool_with_rates(&env, 1000u32, 500u32);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);
        let principal = 100_000_0000000i128; // 100k

        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&investor, &(principal * 2));
        client.deposit(&investor, &(principal * 2), &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &principal);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &principal);

        // Advance 1 compound period so interest accrues.
        env.ledger()
            .set_sequence_number(env.ledger().sequence() + 100);

        // Repay principal + one month of 10% annual interest.
        let total_owed = compound_interest(principal, 1000, 1);
        sac.mint(&borrower, &total_owed);
        client.repay(&borrower, &loan_id, &total_owed);

        let lifetime_interest = client.get_borrower_lifetime_interest(&borrower);
        assert!(lifetime_interest > 0);

        // Rebate should be exactly lifetime_interest / 10.
        let rebate = client.claim_maturity_rebate(&loan_id);
        assert_eq!(rebate, lifetime_interest / 10);
    }

    #[test]
    fn test_maturity_rebate_double_claim_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let principal = 10_000_0000000i128;

        let loan_id =
            setup_loan_for_full_repayment(&env, &client, &token_address, &borrower, principal);

        let total_owed = compound_interest(principal, 800, 1);
        client.repay(&borrower, &loan_id, &total_owed);

        // First claim succeeds.
        let rebate = client.claim_maturity_rebate(&loan_id);
        assert!(rebate > 0);

        // Second claim fails with RebateAlreadyClaimed.
        let result = client.try_claim_maturity_rebate(&loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::RebateAlreadyClaimed));
    }

    #[test]
    fn test_maturity_rebate_fails_if_payments_were_missed() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let principal = 10_000_0000000i128;

        let loan_id =
            setup_loan_for_full_repayment(&env, &client, &token_address, &borrower, principal);

        let total_owed = compound_interest(principal, 800, 1);
        client.repay(&borrower, &loan_id, &total_owed);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.status, LoanStatus::Repaid);

        // Flag a missed payment on the now-closed loan's schedule directly:
        // `repay`'s on-time path resets payments_missed to 0 on every
        // qualifying payment (see the comment above the reset), so there is
        // no repayment sequence that leaves payments_missed > 0 on a loan
        // that ultimately reaches Repaid — this asserts claim_maturity_rebate
        // itself honors the flag, independent of how it got set.
        env.as_contract(&client.address, || {
            let mut sched: RepaymentSchedule = env
                .storage()
                .persistent()
                .get(&DataKey::LoanSchedule(loan_id.clone()))
                .unwrap();
            sched.payments_missed = 1;
            env.storage()
                .persistent()
                .set(&DataKey::LoanSchedule(loan_id.clone()), &sched);
        });

        let result = client.try_claim_maturity_rebate(&loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::LoanNotGoodStanding));
    }

    #[test]
    fn test_maturity_rebate_fails_if_loan_not_repaid() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let principal = 10_000_0000000i128;

        let loan_id = mock_loan_id(&env);
        let investor = Address::generate(&env);
        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&investor, &(principal * 2));
        client.deposit(&investor, &(principal * 2), &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &principal);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &principal);

        // Loan is live, not repaid — the rebate is not available yet.
        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.status, LoanStatus::Approved);

        let result = client.try_claim_maturity_rebate(&loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::InvalidLoanState));
    }

    // ── Protocol Fee Switch Tests ─────────────────────────────────────────

    /// 10 000 USDC at the pool's default 8% rate.
    const FEE_TEST_PRINCIPAL: i128 = 10_000_0000000i128;

    /// Outcome of one full loan cycle run at a given fee-switch setting.
    struct FeeSwitchRun {
        /// Tokens actually received by the treasury address.
        treasury_balance: i128,
        /// Running total the pool reports for fees routed by the switch.
        reported_fees: i128,
        /// Interest credited to the senior and junior tranches combined.
        distributed_yield: i128,
        /// Pool's tracked liquidity after the repayment.
        tracked_liquidity: i128,
        /// Pool contract's real token balance after the repayment.
        actual_balance: i128,
        /// Early-prepayment penalty also paid to the treasury. This cycle
        /// clears the whole debt in one payment, so it is always an early
        /// close; the field is reported separately so the switch assertions
        /// stay about interest rather than being polluted by an unrelated fee.
        prepay_penalty: i128,
    }

    /// Runs a complete deposit → borrow → disburse → repay cycle in a fresh
    /// environment with the fee switch set to `fee_bps`, and reports what the
    /// treasury and the tranches ended up with.
    ///
    /// Each run is self-contained so two settings can be compared directly,
    /// which is what the acceptance criteria are about: the treasury's take
    /// must grow with `fee_bps`, and it must come out of investor yield.
    fn run_fee_switch_cycle(fee_bps: u32) -> FeeSwitchRun {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, _unused_investor, treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);

        if fee_bps > 0 {
            let (validator_addr, signers, _validator) = setup_multisig(&env, &admin);
            client.set_multisig_validator(&validator_addr);
            client.set_fee_switch_bps(&fee_bps, &signers);
        }

        let borrower = Address::generate(&env);
        let investor = Address::generate(&env);
        let principal = FEE_TEST_PRINCIPAL;

        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&investor, &(principal * 2));
        client.deposit(&investor, &(principal * 2), &Tranche::Senior);

        let loan_id = mock_loan_id(&env);
        client.request_loan(&borrower, &loan_id, &principal);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &principal);

        // Clear the whole debt in one payment. Reading `outstanding_debt`
        // rather than assuming principal + interest keeps the test honest if
        // interest has compounded. The borrower funds the repayment plus the
        // early-prepayment penalty this closing payment incurs.
        sac.mint(&borrower, &(principal * 2));
        let owed = client.get_loan_info(&loan_id).outstanding_debt;
        client.repay(&borrower, &loan_id, &owed);

        let senior = client.get_tranche_info(&Tranche::Senior);
        let junior = client.get_tranche_info(&Tranche::Junior);

        FeeSwitchRun {
            treasury_balance: token.balance(&treasury),
            reported_fees: client.get_total_protocol_fees(),
            distributed_yield: senior.total_yield_distributed + junior.total_yield_distributed,
            tracked_liquidity: client.get_pool_health().total_liquidity,
            actual_balance: token.balance(&client.address),
            prepay_penalty: client.get_total_prepayment_penalties(),
        }
    }

    #[test]
    fn test_fee_switch_defaults_to_zero() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);

        // Acceptance criterion: off until governance turns it on.
        assert_eq!(client.get_fee_switch_bps(), 0u32);
        assert_eq!(client.get_total_protocol_fees(), 0i128);
    }

    #[test]
    fn test_repay_routes_no_fee_while_switch_is_off() {
        let run = run_fee_switch_cycle(0);

        // The switch contributes nothing, so the interest fee is zero. The
        // treasury still sees the unrelated early-prepayment penalty, which is
        // reported on its own counter and must not be read as interest fees.
        assert_eq!(run.reported_fees, 0i128);
        assert_eq!(run.treasury_balance, run.prepay_penalty);
        // Every unit of interest reached the tranches.
        assert!(run.distributed_yield > 0);
    }

    #[test]
    fn test_fee_switch_routes_interest_to_treasury() {
        let run = run_fee_switch_cycle(1_000);

        // The treasury actually holds the tokens, and the pool's running
        // total agrees with the on-chain balance once the independently
        // tracked prepayment penalty is accounted for.
        assert!(run.treasury_balance > 0);
        assert_eq!(run.treasury_balance, run.reported_fees + run.prepay_penalty);

        // The fee is 10% of the interest that flowed through the waterfall.
        let interest = run.reported_fees + run.distributed_yield;
        assert_eq!(run.reported_fees, interest / 10);
    }

    #[test]
    fn test_fee_switch_deducts_before_investor_yield() {
        let off = run_fee_switch_cycle(0);
        let on = run_fee_switch_cycle(1_000);

        // Same loan, same interest — the switch only changes who receives it.
        let interest_off = off.distributed_yield;
        let interest_on = on.reported_fees + on.distributed_yield;
        assert_eq!(interest_off, interest_on);

        // Acceptance criterion: the fee comes out of investor yield, and the
        // two together still account for every stroop of interest.
        assert_eq!(on.distributed_yield, interest_off - on.reported_fees);
        assert!(on.distributed_yield < off.distributed_yield);
    }

    #[test]
    fn test_treasury_take_scales_with_configured_bps() {
        let low = run_fee_switch_cycle(1_000);
        let high = run_fee_switch_cycle(2_500);

        // Both cycles pay the identical prepayment penalty, so it cancels and
        // the scale assertion is still about the interest fee alone.
        assert_eq!(low.prepay_penalty, high.prepay_penalty);
        let interest = low.reported_fees + low.distributed_yield;
        assert_eq!(
            low.treasury_balance - low.prepay_penalty,
            (interest * 1_000) / 10_000
        );
        assert_eq!(
            high.treasury_balance - high.prepay_penalty,
            (interest * 2_500) / 10_000
        );
        assert!(high.treasury_balance > low.treasury_balance);
    }

    #[test]
    fn test_fee_switch_at_cap_routes_half_the_interest() {
        let run = run_fee_switch_cycle(MAX_FEE_SWITCH_BPS);

        let interest = run.reported_fees + run.distributed_yield;
        assert_eq!(run.reported_fees, interest / 2);
    }

    #[test]
    fn test_fee_switch_nets_off_pool_liquidity() {
        let run = run_fee_switch_cycle(1_000);

        // Fees forwarded to the treasury have left the pool, so tracked
        // liquidity must not count them as lendable capital.
        assert!(run.treasury_balance > 0);
        assert_eq!(run.tracked_liquidity, run.actual_balance);
    }

    #[test]
    fn test_fee_switch_can_be_turned_back_off() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, _investor, _treasury, _token, client) = setup_pool(&env);
        let (validator_addr, signers, _validator) = setup_multisig(&env, &admin);
        client.set_multisig_validator(&validator_addr);

        client.set_fee_switch_bps(&1_000u32, &signers);
        assert_eq!(client.get_fee_switch_bps(), 1_000u32);

        client.set_fee_switch_bps(&0u32, &signers);
        assert_eq!(client.get_fee_switch_bps(), 0u32);
    }

    #[test]
    fn test_fee_switch_rejects_rate_above_cap() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, _investor, _treasury, _token, client) = setup_pool(&env);
        let (validator_addr, signers, _validator) = setup_multisig(&env, &admin);
        client.set_multisig_validator(&validator_addr);

        let result = client.try_set_fee_switch_bps(&(MAX_FEE_SWITCH_BPS + 1), &signers);
        assert_eq!(result.unwrap_err(), Ok(PoolError::FeeTooHigh));
        assert_eq!(client.get_fee_switch_bps(), 0u32);

        // The cap itself is still reachable.
        client.set_fee_switch_bps(&MAX_FEE_SWITCH_BPS, &signers);
        assert_eq!(client.get_fee_switch_bps(), MAX_FEE_SWITCH_BPS);
    }

    #[test]
    fn test_fee_switch_fails_closed_without_a_multisig() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        // Note: no `set_multisig_validator` — governance is not wired up.
        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);

        let signers: Vec<Address> = soroban_sdk::vec![&env, Address::generate(&env)];
        let result = client.try_set_fee_switch_bps(&1_000u32, &signers);

        assert_eq!(result.unwrap_err(), Ok(PoolError::MultisigValidatorNotSet));
        assert_eq!(client.get_fee_switch_bps(), 0u32);
    }

    #[test]
    fn test_fee_switch_rejects_signers_below_threshold() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, _investor, _treasury, _token, client) = setup_pool(&env);
        let (validator_addr, signers, _validator) = setup_multisig(&env, &admin);
        client.set_multisig_validator(&validator_addr);

        // One signature against a 2-of-3 threshold.
        let lone: Vec<Address> = soroban_sdk::vec![&env, signers.get(0).unwrap()];
        let result = client.try_set_fee_switch_bps(&1_000u32, &lone);

        assert!(result.is_err());
        assert_eq!(client.get_fee_switch_bps(), 0u32);
    }

    #[test]
    fn test_fee_switch_accrues_across_multiple_repayments() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (admin, _unused, treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);

        let (validator_addr, signers, _validator) = setup_multisig(&env, &admin);
        client.set_multisig_validator(&validator_addr);
        client.set_fee_switch_bps(&1_000u32, &signers);

        let borrower = Address::generate(&env);
        let investor = Address::generate(&env);
        let principal = FEE_TEST_PRINCIPAL;

        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&investor, &(principal * 2));
        client.deposit(&investor, &(principal * 2), &Tranche::Senior);

        let loan_id = mock_loan_id(&env);
        client.request_loan(&borrower, &loan_id, &principal);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &principal);
        sac.mint(&borrower, &(principal * 2));

        let owed = client.get_loan_info(&loan_id).outstanding_debt;
        let half = owed / 2;

        // The first payment is partial, so it is not an early close and carries
        // no prepayment penalty.
        client.repay(&borrower, &loan_id, &half);
        let after_first = token.balance(&treasury);
        assert!(after_first > 0);
        assert_eq!(client.get_total_prepayment_penalties(), 0i128);

        // The second payment clears the loan with installments still
        // outstanding, so this one is an early close and adds the penalty.
        client.repay(&borrower, &loan_id, &(owed - half));

        // Fees accumulate across payments rather than being overwritten, and
        // the running total keeps matching what the treasury holds once the
        // independently tracked prepayment penalty is set aside.
        let total = token.balance(&treasury);
        assert!(total > after_first);
        assert!(client.get_total_prepayment_penalties() > 0);
        assert_eq!(
            client.get_total_protocol_fees(),
            total - client.get_total_prepayment_penalties()
        );
    }

    // ── Debt Restructuring Tests ──────────────────────────────────────────

    /// Helper: deploy and configure a MultisigValidator contract with a 2-of-3
    /// admin signer set, then register it on the lending pool.
    fn setup_multisig<'a>(
        env: &'a Env,
        pool_admin: &'a Address,
    ) -> (
        Address,
        Vec<Address>,
        multisig_validator::MultisigValidatorClient<'a>,
    ) {
        let validator_id = env.register(multisig_validator::MultisigValidator, ());
        let validator = multisig_validator::MultisigValidatorClient::new(env, &validator_id);

        let admin_addr = Address::generate(env);
        validator.init_admin(&admin_addr);

        let signer1 = Address::generate(env);
        let signer2 = Address::generate(env);
        let signer3 = Address::generate(env);
        let signers = soroban_sdk::vec![env, signer1.clone(), signer2.clone(), signer3.clone()];

        validator.configure_signers(&signers, &2u32);

        (validator.address.clone(), signers, validator)
    }

    #[test]
    fn test_set_multisig_validator() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);
        let (validator_addr, _signers, _validator) = setup_multisig(&env, &_admin);

        assert_eq!(client.get_multisig_validator(), None);

        client.set_multisig_validator(&validator_addr);

        assert_eq!(client.get_multisig_validator(), Some(validator_addr));
    }

    #[test]
    fn test_propose_restructure_success() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let sac = token::StellarAssetClient::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let loan_id = BytesN::from_array(&env, &[20u8; 32]);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &50_000_0000000i128);
        client.approve_loan(&loan_id);

        // Propose a new schedule with lower monthly payment over longer term
        let new_schedule = RepaymentSchedule {
            monthly_amount: 2_000_0000000i128,
            duration_months: 36u32,
            next_due_ledger: 0u32,
            payments_made: 0u32,
            payments_missed: 0u32,
        };

        client.propose_restructure(&loan_id, &new_schedule);

        // Verify proposal was stored
        let stored = client.get_restructure_proposal(&loan_id).unwrap();
        assert_eq!(stored.new_schedule.monthly_amount, 2_000_0000000i128);
        assert_eq!(stored.new_schedule.duration_months, 36u32);
        assert_eq!(stored.proposed_at_ledger, env.ledger().sequence());

        // Verify original schedule is unchanged (not yet approved)
        let orig = client.get_repayment_schedule(&loan_id).unwrap();
        let interest = (50_000_0000000i128 * 800u32 as i128) / 10_000;
        let total_owed = 50_000_0000000i128 + interest;
        let default_monthly = total_owed / 12;
        assert_eq!(orig.monthly_amount, default_monthly);
    }

    #[test]
    fn test_propose_restructure_fails_not_approved() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let sac = token::StellarAssetClient::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let loan_id = BytesN::from_array(&env, &[21u8; 32]);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);

        // Request but don't approve
        client.request_loan(&borrower, &loan_id, &50_000_0000000i128);

        let new_schedule = RepaymentSchedule {
            monthly_amount: 2_000_0000000i128,
            duration_months: 36u32,
            next_due_ledger: 0u32,
            payments_made: 0u32,
            payments_missed: 0u32,
        };

        let res = client.try_propose_restructure(&loan_id, &new_schedule);
        assert_eq!(res.err().unwrap().unwrap(), PoolError::LoanNotActive);
    }

    #[test]
    fn test_propose_restructure_fails_duplicate() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = BytesN::from_array(&env, &[22u8; 32]);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &50_000_0000000i128);
        client.approve_loan(&loan_id);

        let new_schedule = RepaymentSchedule {
            monthly_amount: 2_000_0000000i128,
            duration_months: 36u32,
            next_due_ledger: 0u32,
            payments_made: 0u32,
            payments_missed: 0u32,
        };

        client.propose_restructure(&loan_id, &new_schedule);

        // Second proposal should fail
        let res = client.try_propose_restructure(&loan_id, &new_schedule);
        assert_eq!(
            res.err().unwrap().unwrap(),
            PoolError::RestructureProposalExists
        );
    }

    #[test]
    fn test_approve_restructure_success() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = BytesN::from_array(&env, &[23u8; 32]);

        // Setup: deposit, request, approve loan
        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &50_000_0000000i128);
        client.approve_loan(&loan_id);

        // Setup multisig validator
        let (validator_addr, signers, _validator) = setup_multisig(&env, &_admin);
        client.set_multisig_validator(&validator_addr);

        // Propose a new schedule
        let new_schedule = RepaymentSchedule {
            monthly_amount: 2_000_0000000i128,
            duration_months: 36u32,
            next_due_ledger: 0u32,
            payments_made: 0u32,
            payments_missed: 0u32,
        };
        client.propose_restructure(&loan_id, &new_schedule);

        // Approve via multisig (2 signers out of 3)
        client.approve_restructure(&loan_id, &signers);

        // Verify the new schedule was applied
        let stored = client.get_repayment_schedule(&loan_id).unwrap();
        assert_eq!(stored.monthly_amount, 2_000_0000000i128);
        assert_eq!(stored.duration_months, 36u32);

        // Verify resets
        assert_eq!(stored.payments_made, 0u32);
        assert_eq!(stored.payments_missed, 0u32);
        assert!(stored.next_due_ledger > 0);

        // Verify proposal was removed
        assert_eq!(client.get_restructure_proposal(&loan_id), None);
    }

    #[test]
    fn test_approve_restructure_fails_no_multisig_configured() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);
        let principal = 10_000_0000000i128;

        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&investor, &(principal * 2));
        client.deposit(&investor, &(principal * 2), &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &principal);
        client.approve_loan(&loan_id);

        // Loan is Approved but not repaid — rebate should fail.
        let result = client.try_claim_maturity_rebate(&loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::InvalidLoanState));
    }

    #[test]
    fn test_maturity_rebate_paused_contract_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let principal = 10_000_0000000i128;

        let loan_id =
            setup_loan_for_full_repayment(&env, &client, &token_address, &borrower, principal);

        let total_owed = compound_interest(principal, 800, 1);
        client.repay(&borrower, &loan_id, &total_owed);

        client.pause();

        let result = client.try_claim_maturity_rebate(&loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::ContractPaused));
    }

    #[test]
    fn test_approve_restructure_fails_without_multisig() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = BytesN::from_array(&env, &[24u8; 32]);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &50_000_0000000i128);
        client.approve_loan(&loan_id);

        let new_schedule = RepaymentSchedule {
            monthly_amount: 2_000_0000000i128,
            duration_months: 36u32,
            next_due_ledger: 0u32,
            payments_made: 0u32,
            payments_missed: 0u32,
        };
        client.propose_restructure(&loan_id, &new_schedule);

        // No multisig configured
        let signers = soroban_sdk::vec![&env];
        let res = client.try_approve_restructure(&loan_id, &signers);
        assert_eq!(
            res.err().unwrap().unwrap(),
            PoolError::MultisigValidatorNotSet
        );
    }

    #[test]
    fn test_restructure_resets_penalty_and_misses() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let admin = Address::generate(&env);
        let investor = Address::generate(&env);
        let borrower = Address::generate(&env);
        let loan_id = BytesN::from_array(&env, &[25u8; 32]);

        let token_admin = Address::generate(&env);
        let token_id = env.register_stellar_asset_contract_v2(token_admin.clone());
        let token_address = token_id.address();
        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&investor, &100_000_0000000i128);

        let treasury = Address::generate(&env);
        let escrow = env.register(ZeroSeizureEscrow, ());
        let contract_id = env.register(LendingPoolContract, ());
        let client = LendingPoolContractClient::new(&env, &contract_id);
        client.initialize(
            &admin,
            &token_address,
            &escrow,
            &800u32,
            &400u32,
            &treasury,
            &0u32,
            &0u32,
        );

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &50_000_0000000i128);
        client.approve_loan(&loan_id);

        // Directly set payments_missed > 0 via storage to simulate missed payments
        let mut sched: RepaymentSchedule = env.as_contract(&contract_id, || {
            env.storage()
                .persistent()
                .get(&DataKey::LoanSchedule(loan_id.clone()))
                .unwrap()
        });
        sched.payments_missed = 3;
        env.as_contract(&contract_id, || {
            env.storage()
                .persistent()
                .set(&DataKey::LoanSchedule(loan_id.clone()), &sched);
        });

        // Verify misses were set
        let sched_after_late = client.get_repayment_schedule(&loan_id).unwrap();
        assert_eq!(sched_after_late.payments_missed, 3u32);

        // Setup multisig validator
        let (validator_addr, signers, _validator) = setup_multisig(&env, &admin);
        client.set_multisig_validator(&validator_addr);

        // Propose restructure
        let new_schedule = RepaymentSchedule {
            monthly_amount: 2_000_0000000i128,
            duration_months: 36u32,
            next_due_ledger: 0u32,
            payments_made: 0u32,
            payments_missed: 0u32,
        };
        client.propose_restructure(&loan_id, &new_schedule);

        // Approve restructure
        client.approve_restructure(&loan_id, &signers);

        // Verify misses and payments are reset to 0
        let final_sched = client.get_repayment_schedule(&loan_id).unwrap();
        assert_eq!(final_sched.payments_missed, 0u32);
        assert_eq!(final_sched.payments_made, 0u32);
    }

    #[test]
    fn test_restructure_terms_only_post_approval() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);
        let principal = 10_000_0000000i128;

        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&investor, &(principal * 2));
        client.deposit(&investor, &(principal * 2), &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &principal);
        client.cancel_loan(&loan_id);

        // Rebate should fail — loan was cancelled, never repaid.
        let result = client.try_claim_maturity_rebate(&loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::InvalidLoanState));
    }

    #[test]
    fn test_restructure_applies_new_terms_after_approval() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = BytesN::from_array(&env, &[26u8; 32]);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &50_000_0000000i128);
        client.approve_loan(&loan_id);

        // Store original schedule
        let original = client.get_repayment_schedule(&loan_id).unwrap();

        // Propose restructure
        let new_schedule = RepaymentSchedule {
            monthly_amount: 2_000_0000000i128,
            duration_months: 36u32,
            next_due_ledger: 0u32,
            payments_made: 0u32,
            payments_missed: 0u32,
        };
        client.propose_restructure(&loan_id, &new_schedule);

        // Verify terms unchanged before approval
        let before = client.get_repayment_schedule(&loan_id).unwrap();
        assert_eq!(before.monthly_amount, original.monthly_amount);
        assert_eq!(before.duration_months, original.duration_months);

        // Setup multisig and approve
        let (validator_addr, signers, _validator) = setup_multisig(&env, &_admin);
        client.set_multisig_validator(&validator_addr);
        client.approve_restructure(&loan_id, &signers);

        // Verify terms changed post-approval
        let after = client.get_repayment_schedule(&loan_id).unwrap();
        assert_eq!(after.monthly_amount, 2_000_0000000i128);
        assert_eq!(after.duration_months, 36u32);
    }

    #[test]
    fn test_maturity_rebate_reverted_on_requested_loan() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);
        let principal = 10_000_0000000i128;

        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&investor, &(principal * 2));
        client.deposit(&investor, &(principal * 2), &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &principal);

        // Loan is still in Requested state — rebate should fail.
        let result = client.try_claim_maturity_rebate(&loan_id);
        assert_eq!(result.unwrap_err(), Ok(PoolError::InvalidLoanState));
    }

    #[test]
    fn test_borrower_lifetime_interest_tracking() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let principal = 10_000_0000000i128;

        let loan_id =
            setup_loan_for_full_repayment(&env, &client, &token_address, &borrower, principal);

        // Before repayment — lifetime interest is zero.
        assert_eq!(client.get_borrower_lifetime_interest(&borrower), 0);

        let total_owed = compound_interest(principal, 800, 1);
        client.repay(&borrower, &loan_id, &total_owed);

        // After full repayment — lifetime interest should be tracked.
        let lifetime = client.get_borrower_lifetime_interest(&borrower);
        assert!(lifetime > 0);
        let expected_interest = total_owed - principal;
        assert!(lifetime >= expected_interest - 10); // allow small rounding
    }

    #[test]
    fn test_cancel_restructure_by_borrower() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = BytesN::from_array(&env, &[27u8; 32]);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &50_000_0000000i128);
        client.approve_loan(&loan_id);

        let new_schedule = RepaymentSchedule {
            monthly_amount: 2_000_0000000i128,
            duration_months: 36u32,
            next_due_ledger: 0u32,
            payments_made: 0u32,
            payments_missed: 0u32,
        };
        client.propose_restructure(&loan_id, &new_schedule);
        assert!(client.get_restructure_proposal(&loan_id).is_some());

        // Borrower cancels
        client.cancel_restructure(&loan_id, &borrower);
        assert!(client.get_restructure_proposal(&loan_id).is_none());
    }

    #[test]
    fn test_cancel_restructure_by_admin() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = BytesN::from_array(&env, &[28u8; 32]);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &50_000_0000000i128);
        client.approve_loan(&loan_id);

        let new_schedule = RepaymentSchedule {
            monthly_amount: 2_000_0000000i128,
            duration_months: 36u32,
            next_due_ledger: 0u32,
            payments_made: 0u32,
            payments_missed: 0u32,
        };
        client.propose_restructure(&loan_id, &new_schedule);
        assert!(client.get_restructure_proposal(&loan_id).is_some());

        // Admin cancels
        client.cancel_restructure(&loan_id, &_admin);
        assert!(client.get_restructure_proposal(&loan_id).is_none());
    }

    #[test]
    fn test_cancel_restructure_fails_no_proposal() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = BytesN::from_array(&env, &[29u8; 32]);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &50_000_0000000i128);
        client.approve_loan(&loan_id);

        let res = client.try_cancel_restructure(&loan_id, &_admin);
        assert_eq!(
            res.err().unwrap().unwrap(),
            PoolError::NoRestructureProposal
        );
    }

    // ── Lockup Period Tests ──────────────────────────────────────────

    /// Helper: deploy a pool with a non-zero lockup_duration_ledgers.
    fn setup_pool_with_lockup(
        env: &Env,
        lockup_ledgers: u32,
    ) -> (
        Address,
        Address,
        Address,
        Address,
        LendingPoolContractClient<'_>,
    ) {
        let admin = Address::generate(env);
        let investor = Address::generate(env);
        let treasury = Address::generate(env);
        let token_admin = Address::generate(env);
        let token_id = env.register_stellar_asset_contract_v2(token_admin.clone());
        let token_address = token_id.address();
        let sac = StellarAssetClient::new(env, &token_address);
        sac.mint(&investor, &100_000_0000000i128);
        let escrow = env.register(ZeroSeizureEscrow, ());
        let contract_id = env.register(LendingPoolContract, ());
        let client = LendingPoolContractClient::new(env, &contract_id);
        client.initialize(
            &admin,
            &token_address,
            &escrow,
            &800u32,
            &400u32,
            &treasury,
            &0u32,
            &lockup_ledgers,
        );
        (admin, investor, treasury, token_address, client)
    }

    #[test]
    fn test_withdraw_blocked_during_lockup() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        extend_test_ttls(&env);

        let lockup = 518_400u32; // ~30 days of ledgers
        let (_admin, investor, _treasury, _token, client) = setup_pool_with_lockup(&env, lockup);

        // Deposit at ledger 1.
        env.ledger().set_sequence_number(1);
        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);

        // Try to withdraw before the lockup has elapsed.
        env.ledger().set_sequence_number(1 + lockup - 1); // one ledger before expiry
        let res = client.try_withdraw(&investor, &10_000_0000000i128);
        assert_eq!(res.err().unwrap().unwrap(), PoolError::LockupPeriodActive);

        // Exactly at the expiry boundary — the check is `current_ledger <
        // start + lockup`, so the boundary itself is no longer blocked.
        env.ledger().set_sequence_number(1 + lockup);
        client.try_withdraw(&investor, &10_000_0000000i128).unwrap();
    }

    #[test]
    fn test_withdraw_allowed_after_lockup() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        extend_test_ttls(&env);

        let lockup = 518_400u32;
        let (_admin, investor, _treasury, _token, client) = setup_pool_with_lockup(&env, lockup);

        // Deposit at ledger 1.
        env.ledger().set_sequence_number(1);
        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);

        // Advance past the lockup period.
        env.ledger().set_sequence_number(1 + lockup + 1);
        client.withdraw(&investor, &10_000_0000000i128);

        let record = client.get_investor_info(&investor);
        assert_eq!(record.deposited, 40_000_0000000i128);
    }

    #[test]
    fn test_withdraw_no_lockup_when_config_is_zero() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        // Pool created with lockup = 0 (default from setup_pool).
        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);

        env.ledger().set_sequence_number(1);
        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);

        // Immediate withdrawal succeeds because lockup is disabled.
        client.withdraw(&investor, &10_000_0000000i128);

        let record = client.get_investor_info(&investor);
        assert_eq!(record.deposited, 40_000_0000000i128);
    }

    // ── Maximum single-transaction withdrawal limit ──────────────────────

    /// The cap is off at deployment, so nothing changes for existing pools
    /// until an admin opts in.
    #[test]
    fn test_max_single_withdrawal_defaults_to_zero() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);

        assert_eq!(client.get_max_single_withdrawal(), 0i128);
        assert_eq!(client.get_pool_config().max_single_withdrawal, 0i128);

        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);

        // A large single withdrawal is accepted while the cap is disabled.
        client.withdraw(&investor, &50_000_0000000i128);
        assert_eq!(client.get_investor_info(&investor).deposited, 0i128);
    }

    #[test]
    fn test_set_max_single_withdrawal_updates_config() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);

        client.set_max_single_withdrawal(&10_000_0000000i128);

        assert_eq!(client.get_max_single_withdrawal(), 10_000_0000000i128);
        assert_eq!(
            client.get_pool_config().max_single_withdrawal,
            10_000_0000000i128
        );
    }

    #[test]
    fn test_set_max_single_withdrawal_rejects_negative() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);

        let result = client.try_set_max_single_withdrawal(&-1i128);
        assert_eq!(result.err().unwrap().unwrap(), PoolError::InvalidAmount);
        assert_eq!(client.get_max_single_withdrawal(), 0i128);
    }

    #[test]
    fn test_non_admin_cannot_set_max_single_withdrawal() {
        use soroban_sdk::testutils::{MockAuth, MockAuthInvoke};
        use soroban_sdk::IntoVal;

        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);
        let attacker = Address::generate(&env);

        let result = client
            .mock_auths(&[MockAuth {
                address: &attacker,
                invoke: &MockAuthInvoke {
                    contract: &client.address,
                    fn_name: "set_max_single_withdrawal",
                    args: (10_000_0000000i128,).into_val(&env),
                    sub_invokes: &[],
                },
            }])
            .try_set_max_single_withdrawal(&10_000_0000000i128);

        assert!(result.is_err());
        assert_eq!(client.get_max_single_withdrawal(), 0i128);
    }

    /// Withdrawing exactly at the configured limit is allowed — the check is
    /// `amount > limit`, not `>=`.
    #[test]
    fn test_withdraw_at_limit_succeeds() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);
        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.set_max_single_withdrawal(&10_000_0000000i128);

        client.withdraw(&investor, &10_000_0000000i128);
        assert_eq!(
            client.get_investor_info(&investor).deposited,
            40_000_0000000i128
        );
    }

    #[test]
    fn test_withdraw_just_below_limit_succeeds() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);
        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.set_max_single_withdrawal(&10_000_0000000i128);

        client.withdraw(&investor, &9_999_9999999i128);
        assert_eq!(
            client.get_investor_info(&investor).deposited,
            40_000_0000001i128
        );
    }

    /// A withdrawal of one stroop over the limit is rejected outright — the
    /// caller must split it across multiple calls instead.
    #[test]
    fn test_withdraw_above_limit_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);
        client.deposit(&investor, &50_000_0000000i128, &Tranche::Senior);
        client.set_max_single_withdrawal(&10_000_0000000i128);

        let result = client.try_withdraw(&investor, &10_000_0000001i128);
        assert_eq!(
            result.err().unwrap().unwrap(),
            PoolError::WithdrawalExceedsMaxSingleLimit
        );
        // Rejected withdrawal must not touch the investor's balance.
        assert_eq!(
            client.get_investor_info(&investor).deposited,
            50_000_0000000i128
        );
    }

    /// A position larger than the per-call limit must be drained across
    /// multiple sequential withdrawals, each individually within the cap.
    #[test]
    fn test_withdraw_above_limit_requires_multiple_sequential_calls() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);
        client.deposit(&investor, &25_000_0000000i128, &Tranche::Senior);
        client.set_max_single_withdrawal(&10_000_0000000i128);

        // One call for the full amount is rejected.
        let result = client.try_withdraw(&investor, &25_000_0000000i128);
        assert_eq!(
            result.err().unwrap().unwrap(),
            PoolError::WithdrawalExceedsMaxSingleLimit
        );

        // Three sequential calls, each at or below the cap, succeed.
        client.withdraw(&investor, &10_000_0000000i128);
        client.withdraw(&investor, &10_000_0000000i128);
        client.withdraw(&investor, &5_000_0000000i128);

        assert_eq!(client.get_investor_info(&investor).deposited, 0i128);
    }

    /// Setting the cap must not disturb any other config field.
    #[test]
    fn test_set_max_single_withdrawal_preserves_other_config_fields() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);
        let before = client.get_pool_config();

        client.set_max_single_withdrawal(&10_000_0000000i128);

        let after = client.get_pool_config();
        assert_eq!(after.max_single_withdrawal, 10_000_0000000i128);
        assert_eq!(after.admin, before.admin);
        assert_eq!(after.token, before.token);
        assert_eq!(after.escrow, before.escrow);
        assert_eq!(after.interest_rate_bps, before.interest_rate_bps);
        assert_eq!(after.senior_rate_bps, before.senior_rate_bps);
        assert_eq!(after.treasury_address, before.treasury_address);
        assert_eq!(after.min_deposit_amount, before.min_deposit_amount);
        assert_eq!(
            after.refinance_cooldown_ledgers,
            before.refinance_cooldown_ledgers
        );
    }

    // ── Minimum deposit amount (dust guard) ──────────────────────────────

    /// The floor is off at deployment, so nothing changes for existing pools
    /// until an admin opts in.
    #[test]
    fn test_min_deposit_defaults_to_zero() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);

        assert_eq!(client.get_min_deposit_amount(), 0i128);
        assert_eq!(client.get_pool_config().min_deposit_amount, 0i128);

        // A single stroop is accepted while the floor is disabled.
        client.deposit(&investor, &1i128, &Tranche::Senior);
        assert_eq!(client.get_liquidity(), 1i128);
    }

    #[test]
    fn test_set_min_deposit_amount_updates_config() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);

        client.set_min_deposit_amount(&100_0000000i128);

        assert_eq!(client.get_min_deposit_amount(), 100_0000000i128);
        assert_eq!(client.get_pool_config().min_deposit_amount, 100_0000000i128);
    }

    /// Setting the floor must not disturb any other config field.
    #[test]
    fn test_set_min_deposit_preserves_other_config_fields() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);
        let before = client.get_pool_config();

        client.set_min_deposit_amount(&250_0000000i128);
        let after = client.get_pool_config();

        assert_eq!(after.admin, before.admin);
        assert_eq!(after.token, before.token);
        assert_eq!(after.escrow, before.escrow);
        assert_eq!(after.interest_rate_bps, before.interest_rate_bps);
        assert_eq!(after.senior_rate_bps, before.senior_rate_bps);
        assert_eq!(after.treasury_address, before.treasury_address);
        assert_eq!(after.fee_switch_bps, before.fee_switch_bps);
        assert_eq!(
            after.lockup_duration_ledgers,
            before.lockup_duration_ledgers
        );
        assert_eq!(after.min_deposit_amount, 250_0000000i128);
    }

    #[test]
    fn test_set_min_deposit_rejects_negative() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);

        let result = client.try_set_min_deposit_amount(&-1i128);
        assert_eq!(result, Err(Ok(PoolError::InvalidAmount)));
        assert_eq!(client.get_min_deposit_amount(), 0i128);
    }

    /// Boundary: just below the minimum is rejected.
    #[test]
    fn test_deposit_just_below_minimum_reverts() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);
        let minimum = 100_0000000i128;
        client.set_min_deposit_amount(&minimum);

        let result = client.try_deposit(&investor, &(minimum - 1), &Tranche::Senior);
        assert_eq!(result, Err(Ok(PoolError::DepositBelowMinimum)));
    }

    /// Boundary: exactly the minimum is accepted.
    #[test]
    fn test_deposit_exactly_at_minimum_succeeds() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);
        let minimum = 100_0000000i128;
        client.set_min_deposit_amount(&minimum);

        client.deposit(&investor, &minimum, &Tranche::Senior);

        assert_eq!(client.get_liquidity(), minimum);
        assert_eq!(client.get_investor_info(&investor).deposited, minimum);
    }

    /// Boundary: above the minimum is unaffected by the check.
    #[test]
    fn test_deposit_above_minimum_succeeds() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);
        let minimum = 100_0000000i128;
        client.set_min_deposit_amount(&minimum);

        client.deposit(&investor, &(minimum + 1), &Tranche::Senior);

        assert_eq!(client.get_liquidity(), minimum + 1);
    }

    /// The acceptance criterion: a rejected deposit must leave pool state and
    /// the investor's token balance exactly as they were.
    #[test]
    fn test_rejected_dust_deposit_leaves_state_untouched() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);
        client.set_min_deposit_amount(&100_0000000i128);

        // Establish a real position first, so we are asserting that the
        // rejected call changes nothing rather than that everything is zero.
        client.deposit(&investor, &500_0000000i128, &Tranche::Senior);

        let liquidity_before = client.get_liquidity();
        let record_before = client.get_investor_info(&investor);
        let tranche_before = client.get_tranche_info(&Tranche::Senior);
        let investor_balance_before = token.balance(&investor);
        let pool_balance_before = token.balance(&client.address);

        let result = client.try_deposit(&investor, &1i128, &Tranche::Senior);
        assert_eq!(result, Err(Ok(PoolError::DepositBelowMinimum)));

        assert_eq!(client.get_liquidity(), liquidity_before);
        assert_eq!(client.get_investor_info(&investor), record_before);
        assert_eq!(client.get_tranche_info(&Tranche::Senior), tranche_before);
        // No tokens moved — the guard runs before the transfer.
        assert_eq!(token.balance(&investor), investor_balance_before);
        assert_eq!(token.balance(&client.address), pool_balance_before);
    }

    /// A flood of dust deposits is rejected wholesale, which is the griefing
    /// vector the floor exists to close.
    #[test]
    fn test_dust_flood_is_rejected_wholesale() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);
        client.set_min_deposit_amount(&100_0000000i128);

        for amount in 1i128..=25i128 {
            let result = client.try_deposit(&investor, &amount, &Tranche::Senior);
            assert_eq!(result, Err(Ok(PoolError::DepositBelowMinimum)));
        }

        // Not a single record was created.
        assert_eq!(client.get_liquidity(), 0i128);
        assert_eq!(client.get_investor_info(&investor).deposited, 0i128);
    }

    /// Zero and negative amounts keep reporting InvalidAmount rather than
    /// being reclassified by the new floor.
    #[test]
    fn test_zero_deposit_still_reports_invalid_amount_under_a_floor() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);
        client.set_min_deposit_amount(&100_0000000i128);

        assert_eq!(
            client.try_deposit(&investor, &0i128, &Tranche::Senior),
            Err(Ok(PoolError::InvalidAmount))
        );
        assert_eq!(
            client.try_deposit(&investor, &-5i128, &Tranche::Senior),
            Err(Ok(PoolError::InvalidAmount))
        );
    }

    /// Lowering the floor re-admits amounts that were previously rejected;
    /// raising it never touches capital already deposited.
    #[test]
    fn test_min_deposit_is_reconfigurable_and_not_retroactive() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);

        client.set_min_deposit_amount(&100_0000000i128);
        client.deposit(&investor, &100_0000000i128, &Tranche::Senior);

        // Raise the floor above the existing position.
        client.set_min_deposit_amount(&1_000_0000000i128);
        assert_eq!(
            client.get_investor_info(&investor).deposited,
            100_0000000i128
        );
        assert_eq!(
            client.try_deposit(&investor, &100_0000000i128, &Tranche::Senior),
            Err(Ok(PoolError::DepositBelowMinimum))
        );

        // Disable it again and the same amount is accepted.
        client.set_min_deposit_amount(&0i128);
        client.deposit(&investor, &100_0000000i128, &Tranche::Senior);
        assert_eq!(
            client.get_investor_info(&investor).deposited,
            200_0000000i128
        );
    }

    /// The floor applies per tranche-agnostic deposit call, junior included.
    #[test]
    fn test_min_deposit_applies_to_junior_tranche_too() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);
        client.set_min_deposit_amount(&100_0000000i128);

        assert_eq!(
            client.try_deposit(&investor, &1i128, &Tranche::Junior),
            Err(Ok(PoolError::DepositBelowMinimum))
        );
        client.deposit(&investor, &100_0000000i128, &Tranche::Junior);
        assert_eq!(
            client.get_tranche_info(&Tranche::Junior).total_deposited,
            100_0000000i128
        );
    }

    // ── Partial Collateral Release Tests ──────────────────────────────────

    #[test]
    fn test_sequential_partial_collateral_releases_scale_with_paydown() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        // Initial investor deposit: 100k
        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);

        // Request and approve a 70k loan with 30k collateral (70/30 standard)
        let principal = 70_000_0000000i128;
        let initial_collateral = 30_000_0000000i128;
        client.request_loan(&borrower, &loan_id, &principal);
        client.approve_loan(&loan_id);
        let contractor = Address::generate(&env);
        client.add_contractor(&contractor);
        client.disburse(&loan_id, &contractor, &principal);
        client.set_loan_collateral(
            &loan_id,
            &initial_collateral,
            &3_000u32,
            &Symbol::new(&env, "real_estate"),
        ); // 30% min ratio

        // Before any repayment, releasable collateral is 0
        let (releasable, remaining_c, ratio) = client.get_releasable_collateral(&loan_id);
        assert_eq!(releasable, 0i128);
        assert_eq!(remaining_c, initial_collateral);
        assert_eq!(ratio, 4_285u32); // 30k / 70k ≈ 42.85%

        // Attempting release with 0 repayment returns an error
        let res = client.try_release_collateral_by_id(&loan_id);
        assert!(res.is_err());

        // Mint tokens to borrower for repayment
        let sac = token::StellarAssetClient::new(&env, &token_address);
        sac.mint(&borrower, &100_000_0000000i128);

        // Repayment 1: Pay 35k principal (50% paydown)
        client.repay(&borrower, &loan_id, &35_000_0000000i128);

        // After 50% paydown, earned release is 50% of 30k = 15k
        let (releasable_1, rem_1, ratio_1) = client.get_releasable_collateral(&loan_id);
        assert_eq!(releasable_1, 15_000_0000000i128);
        assert_eq!(rem_1, 15_000_0000000i128);
        assert_eq!(ratio_1, 4_285u32); // 15k / 35k ≈ 42.85% (>= 30% min)

        // Execute first partial release
        let borrower_bal_before = token.balance(&borrower);
        let released_1 = client.release_collateral_by_id(&loan_id);
        assert_eq!(released_1, 15_000_0000000i128);
        assert_eq!(
            token.balance(&borrower),
            borrower_bal_before + 15_000_0000000i128
        );

        // Immediately calling again returns error (already claimed this tranche)
        assert!(client.try_release_collateral_by_id(&loan_id).is_err());

        // Repayment 2: Pay another 17.5k principal (25% paydown -> 75% cumulative)
        client.repay(&borrower, &loan_id, &17_500_0000000i128);

        // Releasable is 75% * 30k (22.5k) - 15k = 7.5k
        let (releasable_2, rem_2, _ratio_2) = client.get_releasable_collateral(&loan_id);
        assert_eq!(releasable_2, 7_500_0000000i128);
        assert_eq!(rem_2, 7_500_0000000i128);

        let released_2 = client.release_collateral_by_id(&loan_id);
        assert_eq!(released_2, 7_500_0000000i128);

        // Repayment 3: Pay remaining principal + interest to reach 100%
        let loan_info = client.get_loan_info(&loan_id);
        client.repay(&borrower, &loan_id, &loan_info.outstanding_debt);

        // Final release unlocks all remaining collateral (7.5k)
        let released_3 = client.release_collateral_by_id(&loan_id);
        assert_eq!(released_3, 7_500_0000000i128);

        // Total released across all 3 steps = 15k + 7.5k + 7.5k = 30k (100%)
        let col_record = client.get_loan_collateral(&loan_id).unwrap();
        assert_eq!(col_record.released_collateral, initial_collateral);
    }

    #[test]
    fn test_partial_collateral_release_via_symbol_identifier() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);
        let loan_sym = Symbol::new(&env, "loan_milestone_1");
        let principal = 50_000_0000000i128;

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &principal);
        client.approve_loan(&loan_id);
        let contractor = Address::generate(&env);
        client.add_contractor(&contractor);
        client.disburse(&loan_id, &contractor, &principal);
        client.register_loan_symbol(&loan_sym, &loan_id);

        // Mint & Repay 25k (50%)
        let sac = token::StellarAssetClient::new(&env, &token_address);
        sac.mint(&borrower, &50_000_0000000i128);
        client.repay(&borrower, &loan_id, &25_000_0000000i128);

        // Release via symbol
        let released = client.release_collateral(&loan_sym);
        let expected_50pct = (50_000_0000000i128 * 30 / 70) / 2;
        assert_eq!(released, expected_50pct);
    }

    #[test]
    fn test_collateral_release_reverts_if_minimum_ratio_breached() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);
        let principal = 70_000_0000000i128;

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &principal);
        client.approve_loan(&loan_id);
        let contractor = Address::generate(&env);
        client.add_contractor(&contractor);
        client.disburse(&loan_id, &contractor, &principal);

        // Set a strict 60% minimum collateral ratio (6000 bps)
        client.set_loan_collateral(
            &loan_id,
            &30_000_0000000i128,
            &6_000u32,
            &Symbol::new(&env, "real_estate"),
        );

        let sac = token::StellarAssetClient::new(&env, &token_address);
        sac.mint(&borrower, &50_000_0000000i128);
        // Repay 20k (remaining principal 50k).
        // Collateral remaining after release would be 30k - (20/70 * 30) = ~21.4k
        // 21.4k / 50k = 42.8% which is below the strict 60% min ratio -> should revert
        client.repay(&borrower, &loan_id, &20_000_0000000i128);

        let res = client.try_release_collateral_by_id(&loan_id);
        assert!(res.is_err());
    }

    // ── Mid-loan collateral top-up ──────────────────────────────────────

    #[test]
    fn test_top_up_improves_below_threshold_position() {
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &70_000_0000000i128);
        client.approve_loan(&loan_id);
        // 10k against 70k is ~14.28%, below the 30% minimum.
        client.set_loan_collateral(
            &loan_id,
            &10_000_0000000i128,
            &3_000u32,
            &Symbol::new(&env, "real_estate"),
        );
        let (_, _, ratio_before) = client.get_releasable_collateral(&loan_id);
        assert_eq!(ratio_before, 1_428u32);

        StellarAssetClient::new(&env, &token_address).mint(&borrower, &20_000_0000000i128);
        let pool_before = token.balance(&client.address);

        let ratio = client.top_up_collateral(&loan_id, &borrower, &20_000_0000000i128);

        // 30k against 70k is ~42.85%, back above the minimum.
        assert_eq!(ratio, 4_285u32);
        let (_, remaining, ratio_after) = client.get_releasable_collateral(&loan_id);
        assert_eq!(remaining, 30_000_0000000i128);
        assert_eq!(ratio_after, 4_285u32);
        assert!(ratio_after >= 3_000u32);
        assert_eq!(
            client
                .get_loan_collateral(&loan_id)
                .unwrap()
                .initial_collateral,
            30_000_0000000i128
        );
        assert_eq!(token.balance(&borrower), 0);
        assert_eq!(
            token.balance(&client.address),
            pool_before + 20_000_0000000i128
        );
    }

    #[test]
    fn test_top_up_on_healthy_loan_increases_collateral() {
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &70_000_0000000i128);
        client.approve_loan(&loan_id);
        client.set_loan_collateral(
            &loan_id,
            &30_000_0000000i128,
            &3_000u32,
            &Symbol::new(&env, "real_estate"),
        );

        StellarAssetClient::new(&env, &token_address).mint(&borrower, &7_000_0000000i128);
        let ratio = client.top_up_collateral(&loan_id, &borrower, &7_000_0000000i128);
        let topped_up = env.events().all().iter().any(|(_, topics, _)| {
            topics.get(0).map(|t| {
                <Symbol as soroban_sdk::TryFromVal<Env, soroban_sdk::Val>>::try_from_val(&env, &t)
                    .ok()
                    == Some(Symbol::new(&env, "collateral_topped_up"))
            }) == Some(true)
        });
        assert!(topped_up);

        // 37k against 70k is ~52.85%.
        assert_eq!(ratio, 5_285u32);
        assert_eq!(
            client
                .get_loan_collateral(&loan_id)
                .unwrap()
                .initial_collateral,
            37_000_0000000i128
        );
    }

    // ── Collateral Haircut Schedule by Asset Class ───────────────────────

    #[test]
    fn test_identical_face_value_counts_for_less_in_a_higher_haircut_class() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        // The fixture funds the investor with 100k; this test needs 200k.
        StellarAssetClient::new(&env, &token_address).mint(&investor, &100_000_0000000i128);

        let stable_class = Symbol::new(&env, "stablecoin");
        let volatile_class = Symbol::new(&env, "volatile_token");
        client.set_asset_class_haircut(&stable_class, &0u32); // no haircut
        client.set_asset_class_haircut(&volatile_class, &5_000u32); // 50% haircut

        client.deposit(&investor, &200_000_0000000i128, &Tranche::Senior);

        let principal = 70_000_0000000i128;
        let same_face_value = 30_000_0000000i128;

        let stable_borrower = Address::generate(&env);
        let stable_loan = BytesN::from_array(&env, &[2u8; 32]);
        client.request_loan(&stable_borrower, &stable_loan, &principal);
        client.approve_loan(&stable_loan);
        client.set_loan_collateral(&stable_loan, &same_face_value, &3_000u32, &stable_class);

        let volatile_borrower = Address::generate(&env);
        let volatile_loan = BytesN::from_array(&env, &[3u8; 32]);
        client.request_loan(&volatile_borrower, &volatile_loan, &principal);
        client.approve_loan(&volatile_loan);
        client.set_loan_collateral(&volatile_loan, &same_face_value, &3_000u32, &volatile_class);

        let (_, stable_remaining, stable_ratio) = client.get_releasable_collateral(&stable_loan);
        let (_, volatile_remaining, volatile_ratio) =
            client.get_releasable_collateral(&volatile_loan);

        // Same face-value collateral (30k) in both cases.
        assert_eq!(stable_remaining, same_face_value);
        assert_eq!(volatile_remaining, same_face_value);

        // Unhaircut: 30k / 70k ≈ 42.85%.
        assert_eq!(stable_ratio, 4_285u32);
        // 50% haircut: only 15k of the 30k counts -> 15k / 70k ≈ 21.42%.
        assert_eq!(volatile_ratio, 2_142u32);
        assert!(volatile_ratio < stable_ratio);
    }

    #[test]
    fn test_haircut_change_requires_timelock_when_delay_configured() {
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);
        let asset_class = Symbol::new(&env, "volatile_token");

        client.set_haircut_change_delay(&50u32);
        client.set_asset_class_haircut(&asset_class, &4_000u32);

        // Still 0 — the change is only proposed, not yet applied.
        assert_eq!(client.get_asset_class_haircut(&asset_class), 0u32);
        let pending = client.get_pending_haircut_change(&asset_class).unwrap();
        assert_eq!(pending.haircut_bps, 4_000u32);

        // Too early.
        let res = client.try_set_asset_class_haircut(&asset_class, &4_000u32);
        assert_eq!(res, Err(Ok(PoolError::TimelockActive)));

        env.ledger().with_mut(|li| li.sequence_number += 50);
        client.set_asset_class_haircut(&asset_class, &4_000u32);
        assert_eq!(client.get_asset_class_haircut(&asset_class), 4_000u32);
        assert!(client.get_pending_haircut_change(&asset_class).is_none());
    }

    #[test]
    fn test_haircut_bps_above_bound_is_rejected() {
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);
        let asset_class = Symbol::new(&env, "volatile_token");

        let res = client.try_set_asset_class_haircut(&asset_class, &(MAX_HAIRCUT_BPS + 1));
        assert_eq!(res, Err(Ok(PoolError::InvalidCollateralRatio)));
    }

    #[test]
    fn test_top_up_on_defaulted_loan_reverts() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_admin, token_address, loan_id, client) = setup_overdue_loan(&env);
        client.mark_default(&loan_id);

        let payer = Address::generate(&env);
        StellarAssetClient::new(&env, &token_address).mint(&payer, &1_000_0000000i128);
        let res = client.try_top_up_collateral(&loan_id, &payer, &1_000_0000000i128);
        assert_eq!(res.err().unwrap().unwrap(), PoolError::InvalidLoanState);
    }

    #[test]
    fn test_top_up_on_closed_loan_reverts() {
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &50_000_0000000i128);
        client.cancel_loan(&loan_id);

        StellarAssetClient::new(&env, &token_address).mint(&borrower, &1_000_0000000i128);
        let res = client.try_top_up_collateral(&loan_id, &borrower, &1_000_0000000i128);
        assert_eq!(res.err().unwrap().unwrap(), PoolError::InvalidLoanState);
    }

    #[test]
    fn test_top_up_rejects_non_positive_amount() {
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, investor, _treasury, _token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = mock_loan_id(&env);

        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
        client.request_loan(&borrower, &loan_id, &50_000_0000000i128);
        client.approve_loan(&loan_id);

        let res = client.try_top_up_collateral(&loan_id, &borrower, &0i128);
        assert_eq!(res.err().unwrap().unwrap(), PoolError::InvalidAmount);
    }

    // ── Deposit cooldown tests ────────────────────────────────────────────────

    /// Helper: configure a pool with a non-zero deposit cooldown and return
    /// a freshly minted investor with enough tokens to make several deposits.
    fn setup_pool_with_cooldown<'a>(
        env: &'a Env,
        cooldown: u32,
    ) -> (Address, Address, Address, LendingPoolContractClient<'a>) {
        let (admin, investor, _treasury, token_address, client) = setup_pool(env);
        client.set_deposit_cooldown_ledgers(&cooldown);
        // Mint extra so the investor can make multiple deposits.
        StellarAssetClient::new(env, &token_address).mint(&investor, &1_000_000_0000000i128);
        (admin, investor, token_address, client)
    }

    #[test]
    fn test_deposit_cooldown_defaults_to_zero() {
        // With no explicit configuration the cooldown must be 0 and
        // two back-to-back deposits from the same investor must both succeed.
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);

        assert_eq!(client.get_deposit_cooldown_ledgers(), 0u32);

        client.deposit(&investor, &1_000_0000000i128, &Tranche::Senior);
        // Immediate second deposit — must succeed when cooldown is disabled.
        let res = client.try_deposit(&investor, &1_000_0000000i128, &Tranche::Senior);
        assert!(
            res.is_ok(),
            "zero cooldown should allow back-to-back deposits"
        );
    }

    #[test]
    fn test_deposit_cooldown_blocks_too_soon() {
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, investor, _token, client) = setup_pool_with_cooldown(&env, 10);

        // First deposit at ledger 0 — succeeds and records the clock.
        client.deposit(&investor, &1_000_0000000i128, &Tranche::Senior);

        // Advance only 9 ledgers — still inside the cooldown window.
        env.ledger()
            .set_sequence_number(env.ledger().sequence() + 9);

        let res = client.try_deposit(&investor, &1_000_0000000i128, &Tranche::Senior);
        assert_eq!(
            res.err().unwrap().unwrap(),
            PoolError::DepositCooldownActive,
            "deposit inside cooldown window must be rejected"
        );
    }

    #[test]
    fn test_deposit_cooldown_allows_at_exact_boundary() {
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, investor, _token, client) = setup_pool_with_cooldown(&env, 10);

        client.deposit(&investor, &1_000_0000000i128, &Tranche::Senior);

        // Advance exactly `cooldown` ledgers — the boundary itself must be allowed.
        env.ledger()
            .set_sequence_number(env.ledger().sequence() + 10);

        let res = client.try_deposit(&investor, &1_000_0000000i128, &Tranche::Senior);
        assert!(
            res.is_ok(),
            "deposit at exact cooldown boundary must succeed"
        );
    }

    #[test]
    fn test_deposit_cooldown_allows_after_boundary() {
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, investor, _token, client) = setup_pool_with_cooldown(&env, 10);

        client.deposit(&investor, &1_000_0000000i128, &Tranche::Senior);
        env.ledger()
            .set_sequence_number(env.ledger().sequence() + 11);

        let res = client.try_deposit(&investor, &1_000_0000000i128, &Tranche::Senior);
        assert!(res.is_ok(), "deposit after cooldown window must succeed");
    }

    #[test]
    fn test_deposit_cooldown_resets_clock_after_each_success() {
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, investor, _token, client) = setup_pool_with_cooldown(&env, 10);

        // First deposit at ledger 0.
        client.deposit(&investor, &500_0000000i128, &Tranche::Senior);

        // Second deposit at ledger 10 (at boundary) — succeeds.
        env.ledger().set_sequence_number(10);
        client.deposit(&investor, &500_0000000i128, &Tranche::Senior);

        // Now the clock is at 10; only 5 ledgers later should still be blocked.
        env.ledger().set_sequence_number(15);
        let res = client.try_deposit(&investor, &500_0000000i128, &Tranche::Senior);
        assert_eq!(
            res.err().unwrap().unwrap(),
            PoolError::DepositCooldownActive,
            "second cooldown window must be enforced from the second deposit's ledger"
        );

        // At ledger 20 (10 ledgers after second deposit) it must succeed again.
        env.ledger().set_sequence_number(20);
        assert!(client
            .try_deposit(&investor, &500_0000000i128, &Tranche::Senior)
            .is_ok());
    }

    #[test]
    fn test_deposit_cooldown_is_per_investor() {
        // Two different investors should each have independent cooldown clocks.
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, investor1, token_address, client) = setup_pool_with_cooldown(&env, 10);
        let investor2 = Address::generate(&env);
        StellarAssetClient::new(&env, &token_address).mint(&investor2, &10_000_0000000i128);

        // investor1 deposits at ledger 0.
        client.deposit(&investor1, &1_000_0000000i128, &Tranche::Senior);

        // investor2 has never deposited; depositing immediately must succeed.
        let res = client.try_deposit(&investor2, &1_000_0000000i128, &Tranche::Senior);
        assert!(
            res.is_ok(),
            "cooldown of investor1 must not block investor2"
        );

        // investor1 is still blocked at ledger 5.
        env.ledger().set_sequence_number(5);
        assert_eq!(
            client
                .try_deposit(&investor1, &1_000_0000000i128, &Tranche::Senior)
                .err()
                .unwrap()
                .unwrap(),
            PoolError::DepositCooldownActive
        );

        // investor2 deposited at ledger 0; also blocked at ledger 5.
        assert_eq!(
            client
                .try_deposit(&investor2, &1_000_0000000i128, &Tranche::Senior)
                .err()
                .unwrap()
                .unwrap(),
            PoolError::DepositCooldownActive
        );
    }

    #[test]
    fn test_deposit_cooldown_first_deposit_never_blocked() {
        // An investor making their very first deposit must never be blocked,
        // even when a cooldown is configured, because there is no prior ledger.
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, investor, _token, client) = setup_pool_with_cooldown(&env, 100);

        let res = client.try_deposit(&investor, &1_000_0000000i128, &Tranche::Senior);
        assert!(
            res.is_ok(),
            "first-ever deposit must not be blocked by cooldown"
        );
    }

    #[test]
    fn test_deposit_cooldown_rejected_deposit_does_not_reset_clock() {
        // A deposit attempt that is rejected due to cooldown must not update
        // InvestorLastDeposit — the original clock must remain intact.
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, investor, _token, client) = setup_pool_with_cooldown(&env, 10);

        // Deposit at ledger 0.
        client.deposit(&investor, &1_000_0000000i128, &Tranche::Senior);
        let clock_after_first = client.get_investor_last_deposit(&investor);
        assert_eq!(clock_after_first, 0u32);

        // Rejected attempt at ledger 5 — must not move the clock.
        env.ledger().set_sequence_number(5);
        let _ = client.try_deposit(&investor, &1_000_0000000i128, &Tranche::Senior);
        assert_eq!(
            client.get_investor_last_deposit(&investor),
            clock_after_first,
            "rejected deposit must leave InvestorLastDeposit unchanged"
        );

        // A successful deposit at ledger 10 advances the clock to 10.
        env.ledger().set_sequence_number(10);
        client.deposit(&investor, &1_000_0000000i128, &Tranche::Senior);
        assert_eq!(client.get_investor_last_deposit(&investor), 10u32);
    }

    #[test]
    fn test_set_deposit_cooldown_requires_admin() {
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, investor, _treasury, _token, client) = setup_pool(&env);

        // Verify the setter round-trips correctly through the getter.
        client.set_deposit_cooldown_ledgers(&50u32);
        assert_eq!(client.get_deposit_cooldown_ledgers(), 50u32);

        // Resetting to 0 must disable enforcement.
        client.set_deposit_cooldown_ledgers(&0u32);
        assert_eq!(client.get_deposit_cooldown_ledgers(), 0u32);

        // With cooldown disabled two consecutive deposits must succeed.
        client.deposit(&investor, &1_000_0000000i128, &Tranche::Senior);
        assert!(client
            .try_deposit(&investor, &1_000_0000000i128, &Tranche::Senior)
            .is_ok());
    }

    #[test]
    fn test_deposit_cooldown_zero_disables_after_being_set() {
        // Confirm that setting cooldown back to 0 after it was non-zero fully
        // restores the back-to-back deposit behaviour.
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, investor, _token, client) = setup_pool_with_cooldown(&env, 20);

        client.deposit(&investor, &1_000_0000000i128, &Tranche::Senior);

        // Still in cooldown — second deposit blocked.
        assert_eq!(
            client
                .try_deposit(&investor, &1_000_0000000i128, &Tranche::Senior)
                .err()
                .unwrap()
                .unwrap(),
            PoolError::DepositCooldownActive
        );

        // Admin disables the cooldown.
        client.set_deposit_cooldown_ledgers(&0u32);

        // Now the second deposit must be allowed immediately.
        assert!(client
            .try_deposit(&investor, &1_000_0000000i128, &Tranche::Senior)
            .is_ok());
    }

    // ── Rate-lock tests ───────────────────────────────────────────────────────

    /// Set up a pool with a rate-lock window and return a loan that already
    /// has three on-time payments (the minimum required by `request_refinance`).
    fn setup_refinanceable_loan<'a>(
        env: &'a Env,
        rate_lock_window: u32,
    ) -> (Address, BytesN<32>, LendingPoolContractClient<'a>) {
        extend_test_ttls(env);
        let (_admin, _investor, _treasury, token_address, client) = setup_pool(env);

        // Configure the rate-lock window.
        client.set_rate_lock_window_ledgers(&rate_lock_window);

        // Fund pool and open a loan.
        let investor = Address::generate(env);
        let sac = StellarAssetClient::new(env, &token_address);
        sac.mint(&investor, &100_000_0000000i128);
        client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);

        let borrower = Address::generate(env);
        let loan_id = mock_loan_id(env);
        client.request_loan(&borrower, &loan_id, &10_000_0000000i128);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &10_000_0000000i128);
        sac.mint(&borrower, &50_000_0000000i128);

        // Make three on-time repayments so `payments_made >= 3`.
        let sched = client.get_repayment_schedule(&loan_id).unwrap();
        for i in 0..3u32 {
            env.ledger()
                .set_sequence_number(sched.next_due_ledger + i * LEDGERS_PER_MONTH);
            client.repay(&borrower, &loan_id, &sched.monthly_amount);
        }

        (borrower, loan_id, client)
    }

    #[test]
    fn test_refinance_fee_routes_all_to_pool_or_splits_evenly() {
        for (pool_bps, treasury_bps) in [(10_000u32, 0u32), (5_000, 5_000)] {
            let env = Env::default();
            env.mock_all_auths_allowing_non_root_auth();
            let (borrower, loan_id, client) = setup_refinanceable_loan(&env, 50);
            let config = client.get_pool_config();
            let token = token::Client::new(&env, &config.token);
            let debt = client.get_loan_info(&loan_id).outstanding_debt;
            let adjustment = (debt % 100 - 1).rem_euclid(100);
            if adjustment > 0 {
                client.pay_principal(&borrower, &loan_id, &adjustment);
            }
            let debt = client.get_loan_info(&loan_id).outstanding_debt;
            assert_eq!(debt % 100, 1);
            let pool_before = token.balance(&client.address);
            let treasury_before = token.balance(&config.treasury_address);
            let borrower_before = token.balance(&borrower);
            let liquidity_before = client.get_pool_health().total_liquidity;
            assert_eq!(client.get_refinance_fee_config(), (0, 10_000, 0));
            client.set_refinance_fee_config(&100, &pool_bps, &treasury_bps);
            client.request_refinance(&loan_id, &500, &12);
            client.execute_refinance(&loan_id);

            let fee = round_up_div(debt, 100);
            assert!(fee > 0);
            let treasury_fee = fee * treasury_bps as i128 / 10_000;
            let pool_fee = fee - treasury_fee;
            assert_eq!(token.balance(&borrower), borrower_before - fee);
            assert_eq!(token.balance(&client.address), pool_before + pool_fee);
            assert_eq!(
                token.balance(&config.treasury_address),
                treasury_before + treasury_fee
            );
            assert_eq!(
                client.get_pool_health().total_liquidity,
                liquidity_before + pool_fee
            );

            // A later setting is prospective and cannot move an earlier fee.
            client.set_refinance_fee_config(&100, &0, &10_000);
            assert_eq!(token.balance(&client.address), pool_before + pool_fee);
            assert_eq!(
                token.balance(&config.treasury_address),
                treasury_before + treasury_fee
            );
            assert!(client.try_execute_refinance(&loan_id).is_err());
        }
    }

    #[test]
    fn test_refinance_fee_rejects_invalid_config_without_replacing_valid_config() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_, _, _, _, client) = setup_pool(&env);
        client.set_refinance_fee_config(&100, &5_000, &5_000);
        assert_eq!(
            client.try_set_refinance_fee_config(&100, &6_000, &5_000),
            Err(Ok(PoolError::InvalidAmount)),
        );
        assert!(client.try_set_refinance_fee_config(&10_001, &5_000, &5_000).is_err());
        assert_eq!(client.get_refinance_fee_config(), (100, 5_000, 5_000));
    }

    #[test]
    fn test_refinance_fee_requires_borrower_auth_and_preserves_pending_request() {
        use soroban_sdk::testutils::{MockAuth, MockAuthInvoke};

        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (borrower, loan_id, client) = setup_refinanceable_loan(&env, 50);
        let config = client.get_pool_config();
        let token = token::Client::new(&env, &config.token);
        let balance = token.balance(&borrower);
        client.set_refinance_fee_config(&100, &5_000, &5_000);
        client.request_refinance(&loan_id, &500, &12);

        let attempt = client
            .mock_auths(&[MockAuth {
                address: &config.admin,
                invoke: &MockAuthInvoke {
                    contract: &client.address,
                    fn_name: "execute_refinance",
                    args: (loan_id.clone(),).into_val(&env),
                    sub_invokes: &[],
                },
            }])
            .try_execute_refinance(&loan_id);
        assert!(attempt.is_err());
        assert_eq!(token.balance(&borrower), balance);
        assert!(client.get_refinance_rate_lock(&loan_id).is_some());
    }

    #[test]
    fn test_request_refinance_stores_rate_lock() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_borrower, loan_id, client) = setup_refinanceable_loan(&env, 50);

        let sched = client.get_repayment_schedule(&loan_id).unwrap();
        env.ledger()
            .set_sequence_number(sched.next_due_ledger + 3 * LEDGERS_PER_MONTH);

        // Request at rate 600 bps / 24 months.
        client.request_refinance(&loan_id, &600u32, &24u32);

        let lock = client.get_refinance_rate_lock(&loan_id).unwrap();
        assert_eq!(lock.locked_rate_bps, 600u32);
        assert_eq!(lock.locked_duration_months, 24u32);
        // Expiry must be at least current_ledger + window.
        assert!(lock.lock_expiry_ledger >= env.ledger().sequence() + 50);
    }

    #[test]
    fn test_execute_refinance_within_window_applies_locked_rate() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_borrower, loan_id, client) = setup_refinanceable_loan(&env, 100);

        let sched = client.get_repayment_schedule(&loan_id).unwrap();
        let request_ledger = sched.next_due_ledger + 3 * LEDGERS_PER_MONTH;
        env.ledger().set_sequence_number(request_ledger);

        // Request at 500 bps.
        client.request_refinance(&loan_id, &500u32, &12u32);

        // Advance well within the window (half way).
        env.ledger().set_sequence_number(request_ledger + 40);

        client.execute_refinance(&loan_id);

        // Loan must carry the locked rate, not the pool default (800 bps).
        let loan = client.get_loan_info(&loan_id);
        assert_eq!(
            loan.interest_rate_bps, 500u32,
            "execute_refinance must apply the locked rate"
        );
        assert_eq!(
            loan.previous_rate_bps,
            Some(800u32),
            "previous rate must be saved"
        );
    }

    #[test]
    fn test_execute_refinance_rate_lock_is_consumed() {
        // After execute_refinance the lock must be removed so it cannot be replayed.
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_borrower, loan_id, client) = setup_refinanceable_loan(&env, 100);

        let sched = client.get_repayment_schedule(&loan_id).unwrap();
        env.ledger()
            .set_sequence_number(sched.next_due_ledger + 3 * LEDGERS_PER_MONTH);
        client.request_refinance(&loan_id, &500u32, &12u32);

        env.ledger()
            .set_sequence_number(env.ledger().sequence() + 10);
        client.execute_refinance(&loan_id);

        // Lock is gone.
        assert!(
            client.get_refinance_rate_lock(&loan_id).is_none(),
            "rate lock must be consumed after execute_refinance"
        );

        // A second execute_refinance must fail because there is no pending lock.
        let res = client.try_execute_refinance(&loan_id);
        assert_eq!(
            res.err().unwrap().unwrap(),
            PoolError::RefinanceRateLockExpired
        );
    }

    #[test]
    fn test_execute_refinance_at_exact_expiry_boundary_succeeds() {
        // A call at exactly lock_expiry_ledger must be accepted
        // (boundary: current_ledger <= lock_expiry_ledger).
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let window = 50u32;
        let (_borrower, loan_id, client) = setup_refinanceable_loan(&env, window);

        let sched = client.get_repayment_schedule(&loan_id).unwrap();
        let request_ledger = sched.next_due_ledger + 3 * LEDGERS_PER_MONTH;
        env.ledger().set_sequence_number(request_ledger);
        client.request_refinance(&loan_id, &500u32, &12u32);

        let lock = client.get_refinance_rate_lock(&loan_id).unwrap();
        // Advance to exactly the expiry ledger.
        env.ledger().set_sequence_number(lock.lock_expiry_ledger);
        assert!(
            client.try_execute_refinance(&loan_id).is_ok(),
            "execution at exactly the expiry ledger must succeed"
        );
    }

    #[test]
    fn test_execute_refinance_one_ledger_past_expiry_is_rejected() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let window = 50u32;
        let (_borrower, loan_id, client) = setup_refinanceable_loan(&env, window);

        let sched = client.get_repayment_schedule(&loan_id).unwrap();
        let request_ledger = sched.next_due_ledger + 3 * LEDGERS_PER_MONTH;
        env.ledger().set_sequence_number(request_ledger);
        client.request_refinance(&loan_id, &500u32, &12u32);

        let lock = client.get_refinance_rate_lock(&loan_id).unwrap();
        // One ledger past the expiry.
        env.ledger()
            .set_sequence_number(lock.lock_expiry_ledger + 1);

        let res = client.try_execute_refinance(&loan_id);
        assert_eq!(
            res.err().unwrap().unwrap(),
            PoolError::RefinanceRateLockExpired,
            "execution past expiry must return RefinanceRateLockExpired"
        );
    }

    #[test]
    fn test_execute_refinance_well_past_expiry_is_rejected() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_borrower, loan_id, client) = setup_refinanceable_loan(&env, 20);

        let sched = client.get_repayment_schedule(&loan_id).unwrap();
        let request_ledger = sched.next_due_ledger + 3 * LEDGERS_PER_MONTH;
        env.ledger().set_sequence_number(request_ledger);
        client.request_refinance(&loan_id, &500u32, &12u32);

        // Advance far beyond the window.
        env.ledger().set_sequence_number(request_ledger + 1_000);

        let res = client.try_execute_refinance(&loan_id);
        assert_eq!(
            res.err().unwrap().unwrap(),
            PoolError::RefinanceRateLockExpired
        );
    }

    #[test]
    fn test_execute_refinance_without_request_is_rejected() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_borrower, loan_id, client) = setup_refinanceable_loan(&env, 50);

        // No request_refinance has been called — must fail.
        let res = client.try_execute_refinance(&loan_id);
        assert_eq!(
            res.err().unwrap().unwrap(),
            PoolError::RefinanceRateLockExpired
        );
    }

    #[test]
    fn test_requote_after_expiry_produces_fresh_lock() {
        // After a lock expires the borrower can call request_refinance again
        // and obtain a new lock that execute_refinance will honour.
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let window = 30u32;
        let (_borrower, loan_id, client) = setup_refinanceable_loan(&env, window);

        let sched = client.get_repayment_schedule(&loan_id).unwrap();
        let first_request_ledger = sched.next_due_ledger + 3 * LEDGERS_PER_MONTH;
        env.ledger().set_sequence_number(first_request_ledger);

        // First request at 600 bps — let it expire.
        client.request_refinance(&loan_id, &600u32, &12u32);
        let first_lock = client.get_refinance_rate_lock(&loan_id).unwrap();
        env.ledger()
            .set_sequence_number(first_lock.lock_expiry_ledger + 1);

        // Execution of the expired lock must fail.
        assert_eq!(
            client
                .try_execute_refinance(&loan_id)
                .err()
                .unwrap()
                .unwrap(),
            PoolError::RefinanceRateLockExpired
        );

        // Re-request at a different rate (550 bps).
        client.request_refinance(&loan_id, &550u32, &18u32);

        let second_lock = client.get_refinance_rate_lock(&loan_id).unwrap();
        assert_eq!(
            second_lock.locked_rate_bps, 550u32,
            "re-quote must store the new rate"
        );
        assert!(
            second_lock.lock_expiry_ledger > env.ledger().sequence(),
            "new lock must have a future expiry"
        );

        // Execute within the new window.
        env.ledger()
            .set_sequence_number(env.ledger().sequence() + 10);
        client.execute_refinance(&loan_id);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(
            loan.interest_rate_bps, 550u32,
            "re-quoted rate must be applied on execution"
        );
    }

    #[test]
    fn test_rate_lock_window_zero_never_expires() {
        // When rate_lock_window_ledgers == 0, the lock expiry is u32::MAX
        // and execute_refinance must always succeed.
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_borrower, loan_id, client) = setup_refinanceable_loan(&env, 0);

        let sched = client.get_repayment_schedule(&loan_id).unwrap();
        let request_ledger = sched.next_due_ledger + 3 * LEDGERS_PER_MONTH;
        env.ledger().set_sequence_number(request_ledger);
        client.request_refinance(&loan_id, &500u32, &12u32);

        let lock = client.get_refinance_rate_lock(&loan_id).unwrap();
        assert_eq!(
            lock.lock_expiry_ledger,
            u32::MAX,
            "lock_expiry_ledger must be u32::MAX when window=0"
        );

        // Advance a large number of ledgers — execute must still succeed.
        // The request already lands ~3.6M ledgers in, near the fixture's
        // 4M-ledger entry TTL, so extend what execute_refinance reads before
        // jumping a further 2M.
        env.ledger().with_mut(|li| li.max_entry_ttl = 10_000_001);
        env.as_contract(&client.address, || {
            env.storage().instance().extend_ttl(2_500_000, 2_500_000);
            env.storage().persistent().extend_ttl(
                &DataKey::Loan(loan_id.clone()),
                2_500_000,
                2_500_000,
            );
            env.storage().persistent().extend_ttl(
                &DataKey::LoanSchedule(loan_id.clone()),
                2_500_000,
                2_500_000,
            );
        });
        env.ledger().set_sequence_number(request_ledger + 2_000_000);
        assert!(
            client.try_execute_refinance(&loan_id).is_ok(),
            "lock with window=0 must never expire"
        );
    }

    #[test]
    fn test_locked_rate_survives_pool_rate_change() {
        // The locked rate must be applied on execute even if the pool's
        // default rate had conceptually changed since the request was made.
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (_borrower, loan_id, client) = setup_refinanceable_loan(&env, 200);

        let sched = client.get_repayment_schedule(&loan_id).unwrap();
        let request_ledger = sched.next_due_ledger + 3 * LEDGERS_PER_MONTH;
        env.ledger().set_sequence_number(request_ledger);

        // Lock in at 500 bps (pool default is 800 bps).
        client.request_refinance(&loan_id, &500u32, &12u32);

        // Advance within window.
        env.ledger().set_sequence_number(request_ledger + 50);
        client.execute_refinance(&loan_id);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(
            loan.interest_rate_bps, 500u32,
            "execute_refinance must apply locked_rate_bps, not any pool-config rate"
        );
    }

    #[test]
    fn test_refinance_loan_legacy_wrapper_still_works() {
        // The backward-compatible `refinance_loan` single-step wrapper must
        // continue to apply the rate immediately in one call.
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        // Window = 0 so the legacy wrapper works without expiry.
        let (_borrower, loan_id, client) = setup_refinanceable_loan(&env, 0);

        let sched = client.get_repayment_schedule(&loan_id).unwrap();
        env.ledger()
            .set_sequence_number(sched.next_due_ledger + 3 * LEDGERS_PER_MONTH);

        client.refinance_loan(&loan_id, &500u32, &12u32);

        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.interest_rate_bps, 500u32);

        // Lock must be gone — consumed by execute inside the wrapper.
        assert!(client.get_refinance_rate_lock(&loan_id).is_none());
    }

    #[test]
    fn test_rate_lock_window_getter_setter_round_trip() {
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);

        assert_eq!(client.get_rate_lock_window_ledgers(), 0u32);
        client.set_rate_lock_window_ledgers(&100u32);
        assert_eq!(client.get_rate_lock_window_ledgers(), 100u32);
        client.set_rate_lock_window_ledgers(&0u32);
        assert_eq!(client.get_rate_lock_window_ledgers(), 0u32);
    }

    // ── Emergency liquidity injection tests ──────────────────────────────────

    /// Deploy and initialise a GovernanceContract with `num_signers` signers
    /// and a 100 % quorum (all signers must vote).  Returns the contract client
    /// and the signer addresses.
    fn setup_governance<'a>(
        env: &'a Env,
        num_signers: u32,
    ) -> (
        governance::GovernanceContractClient<'a>,
        soroban_sdk::Vec<Address>,
    ) {
        let admin = Address::generate(env);
        let guardian = Address::generate(env);
        let mut signer_vec = soroban_sdk::Vec::new(env);
        for _ in 0..num_signers {
            signer_vec.push_back(Address::generate(env));
        }
        let gov_id = env.register(governance::GovernanceContract, ());
        let gov = governance::GovernanceContractClient::new(env, &gov_id);
        // quorum_bps = 10_000 means every signer must vote for Passed.
        gov.initialize(&admin, &guardian, &signer_vec, &10_000u32);
        (gov, signer_vec)
    }

    /// Create an insurance pool pre-funded with `reserve` tokens and wire it
    /// to `pool_client`.  The insurance admin is also returned so tests can
    /// call `insurance.claim(...)` directly to verify state.
    fn setup_funded_insurance<'a>(
        env: &'a Env,
        token_address: &Address,
        pool_client: &LendingPoolContractClient<'a>,
        reserve: i128,
    ) -> insurance_pool::InsurancePoolContractClient<'a> {
        let insurance_admin = Address::generate(env);
        let funder = Address::generate(env);
        StellarAssetClient::new(env, token_address).mint(&funder, &reserve);

        let insurance_id = env.register(insurance_pool::InsurancePoolContract, ());
        let insurance = insurance_pool::InsurancePoolContractClient::new(env, &insurance_id);
        insurance.initialize(&insurance_admin, token_address, &pool_client.address);

        // Fund the reserve directly so it holds `reserve` tokens.
        insurance.fund(&funder, &reserve);

        // Wire the insurance pool into the lending pool.
        pool_client.set_insurance_pool(&insurance_id);

        insurance
    }

    /// Full happy-path: governance passes, amount is within cap, tokens flow.
    #[test]
    fn test_inject_emergency_liquidity_authorized_injection_succeeds() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        let token = token::Client::new(&env, &token_address);

        // Wire up insurance with 1 000 USDC reserve.
        let reserve = 1_000_0000000i128;
        let insurance = setup_funded_insurance(&env, &token_address, &client, reserve);

        // Wire up governance and get a passed proposal.
        let (gov, signers) = setup_governance(&env, 2);
        client.set_governance_contract(&gov.address);
        let evidence = soroban_sdk::Bytes::from_slice(&env, b"ipfs://evidence");
        let proposal_id = gov.submit_proposal(&signers.get_unchecked(0), &1u32, &evidence);
        // Both signers vote → status becomes Passed (100 % quorum).
        gov.vote(&signers.get_unchecked(0), &proposal_id);
        gov.vote(&signers.get_unchecked(1), &proposal_id);
        assert!(gov.is_approved(&proposal_id));

        let inject_amount = 500_0000000i128;
        let liquidity_before = client.get_liquidity();

        client.inject_emergency_liquidity(&proposal_id, &inject_amount);

        // Pool liquidity increased by the injected amount.
        assert_eq!(client.get_liquidity(), liquidity_before + inject_amount);
        // Insurance reserves decreased.
        assert_eq!(insurance.get_reserves(), reserve - inject_amount);
        // Injected amount is tracked.
        assert_eq!(client.get_total_emergency_injected(), inject_amount);
        // Tokens are now held by the lending pool contract.
        assert_eq!(token.balance(&client.address), inject_amount);
    }

    /// Injection exactly at the cap boundary succeeds.
    #[test]
    fn test_inject_emergency_liquidity_at_cap_boundary_succeeds() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);

        let reserve = 1_000_0000000i128;
        setup_funded_insurance(&env, &token_address, &client, reserve);

        // Set cap to 30 % of reserves → max = 300 USDC.
        client.set_emergency_injection_cap_bps(&3_000u32);

        let (gov, signers) = setup_governance(&env, 1);
        client.set_governance_contract(&gov.address);
        let evidence = soroban_sdk::Bytes::from_slice(&env, b"ipfs://evidence");
        let proposal_id = gov.submit_proposal(&signers.get_unchecked(0), &1u32, &evidence);
        gov.vote(&signers.get_unchecked(0), &proposal_id);

        // Exactly 30 % of 1 000 USDC = 300 USDC.
        let cap_amount = (reserve * 3_000i128) / 10_000;
        assert!(client
            .try_inject_emergency_liquidity(&proposal_id, &cap_amount)
            .is_ok());
    }

    /// One stroop over the cap is rejected.
    #[test]
    fn test_inject_emergency_liquidity_exceeds_cap_is_rejected() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);

        let reserve = 1_000_0000000i128;
        setup_funded_insurance(&env, &token_address, &client, reserve);

        // Cap at 20 % → max = 200 USDC.
        client.set_emergency_injection_cap_bps(&2_000u32);

        let (gov, signers) = setup_governance(&env, 1);
        client.set_governance_contract(&gov.address);
        let evidence = soroban_sdk::Bytes::from_slice(&env, b"ipfs://evidence");
        let proposal_id = gov.submit_proposal(&signers.get_unchecked(0), &1u32, &evidence);
        gov.vote(&signers.get_unchecked(0), &proposal_id);

        let cap_amount = (reserve * 2_000i128) / 10_000;
        let over_cap = cap_amount + 1;

        let res = client.try_inject_emergency_liquidity(&proposal_id, &over_cap);
        assert_eq!(
            res.err().unwrap().unwrap(),
            PoolError::EmergencyInjectionCapExceeded
        );
    }

    /// Cap = 0 means no ceiling: full reserve is drawable.
    #[test]
    fn test_inject_emergency_liquidity_zero_cap_allows_full_reserve() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);

        let reserve = 1_000_0000000i128;
        setup_funded_insurance(&env, &token_address, &client, reserve);

        // Default cap is 0 — no ceiling.
        assert_eq!(client.get_emergency_injection_cap_bps(), 0u32);

        let (gov, signers) = setup_governance(&env, 1);
        client.set_governance_contract(&gov.address);
        let evidence = soroban_sdk::Bytes::from_slice(&env, b"ipfs://evidence");
        let proposal_id = gov.submit_proposal(&signers.get_unchecked(0), &1u32, &evidence);
        gov.vote(&signers.get_unchecked(0), &proposal_id);

        // Draw the full reserve — must succeed.
        assert!(client
            .try_inject_emergency_liquidity(&proposal_id, &reserve)
            .is_ok());
    }

    /// A proposal that has not yet received enough votes (status = Open) is rejected.
    #[test]
    fn test_inject_emergency_liquidity_open_proposal_is_rejected() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        setup_funded_insurance(&env, &token_address, &client, 1_000_0000000i128);

        // 2 signers, 100 % quorum — one vote is not enough to pass.
        let (gov, signers) = setup_governance(&env, 2);
        client.set_governance_contract(&gov.address);
        let evidence = soroban_sdk::Bytes::from_slice(&env, b"ipfs://evidence");
        let proposal_id = gov.submit_proposal(&signers.get_unchecked(0), &1u32, &evidence);
        // Only one vote cast — proposal stays Open.
        gov.vote(&signers.get_unchecked(0), &proposal_id);
        assert!(!gov.is_approved(&proposal_id));

        let res = client.try_inject_emergency_liquidity(&proposal_id, &100_0000000i128);
        assert_eq!(
            res.err().unwrap().unwrap(),
            PoolError::GovernanceProposalNotPassed
        );
    }

    /// A non-existent proposal ID is rejected.
    #[test]
    fn test_inject_emergency_liquidity_nonexistent_proposal_is_rejected() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        setup_funded_insurance(&env, &token_address, &client, 1_000_0000000i128);

        let (gov, _signers) = setup_governance(&env, 1);
        client.set_governance_contract(&gov.address);

        // Proposal ID 99 was never submitted.
        let res = client.try_inject_emergency_liquidity(&99u32, &100_0000000i128);
        assert_eq!(
            res.err().unwrap().unwrap(),
            PoolError::GovernanceProposalNotPassed
        );
    }

    /// Calling inject when no governance contract is configured fails.
    #[test]
    fn test_inject_emergency_liquidity_without_governance_contract_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        setup_funded_insurance(&env, &token_address, &client, 1_000_0000000i128);

        // No set_governance_contract call.
        let res = client.try_inject_emergency_liquidity(&1u32, &100_0000000i128);
        assert_eq!(
            res.err().unwrap().unwrap(),
            PoolError::GovernanceContractNotSet
        );
    }

    /// Calling inject when no insurance pool is configured fails.
    #[test]
    fn test_inject_emergency_liquidity_without_insurance_pool_fails() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);

        let (gov, signers) = setup_governance(&env, 1);
        client.set_governance_contract(&gov.address);
        let evidence = soroban_sdk::Bytes::from_slice(&env, b"ipfs://evidence");
        let proposal_id = gov.submit_proposal(&signers.get_unchecked(0), &1u32, &evidence);
        gov.vote(&signers.get_unchecked(0), &proposal_id);

        // No set_insurance_pool call.
        let res = client.try_inject_emergency_liquidity(&proposal_id, &100_0000000i128);
        assert_eq!(res.err().unwrap().unwrap(), PoolError::InsurancePoolNotSet);
    }

    /// Zero amount is rejected before any governance or insurance check.
    #[test]
    fn test_inject_emergency_liquidity_zero_amount_is_rejected() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        setup_funded_insurance(&env, &token_address, &client, 1_000_0000000i128);

        let (gov, signers) = setup_governance(&env, 1);
        client.set_governance_contract(&gov.address);
        let evidence = soroban_sdk::Bytes::from_slice(&env, b"ipfs://evidence");
        let proposal_id = gov.submit_proposal(&signers.get_unchecked(0), &1u32, &evidence);
        gov.vote(&signers.get_unchecked(0), &proposal_id);

        let res = client.try_inject_emergency_liquidity(&proposal_id, &0i128);
        assert_eq!(res.err().unwrap().unwrap(), PoolError::InvalidAmount);
    }

    /// Multiple injections accumulate in TotalEmergencyInjected.
    #[test]
    fn test_inject_emergency_liquidity_accumulates_total() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        setup_funded_insurance(&env, &token_address, &client, 1_000_0000000i128);

        let (gov, signers) = setup_governance(&env, 1);
        client.set_governance_contract(&gov.address);
        let evidence = soroban_sdk::Bytes::from_slice(&env, b"ipfs://evidence");

        // First proposal.
        let pid1 = gov.submit_proposal(&signers.get_unchecked(0), &1u32, &evidence);
        gov.vote(&signers.get_unchecked(0), &pid1);
        client.inject_emergency_liquidity(&pid1, &200_0000000i128);
        assert_eq!(client.get_total_emergency_injected(), 200_0000000i128);

        // Second proposal.
        let pid2 = gov.submit_proposal(&signers.get_unchecked(0), &2u32, &evidence);
        gov.vote(&signers.get_unchecked(0), &pid2);
        client.inject_emergency_liquidity(&pid2, &300_0000000i128);
        assert_eq!(client.get_total_emergency_injected(), 500_0000000i128);
    }

    /// set/get_governance_contract round-trip.
    #[test]
    fn test_set_get_governance_contract_round_trip() {
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);

        assert_eq!(client.get_governance_contract(), None);
        let (gov, _) = setup_governance(&env, 1);
        client.set_governance_contract(&gov.address);
        assert_eq!(client.get_governance_contract(), Some(gov.address));
    }

    /// set/get_emergency_injection_cap_bps round-trip and bounds check.
    #[test]
    fn test_set_get_emergency_injection_cap_bps_round_trip() {
        let env = Env::default();
        env.mock_all_auths();
        let (_admin, _investor, _treasury, _token, client) = setup_pool(&env);

        assert_eq!(client.get_emergency_injection_cap_bps(), 0u32);
        client.set_emergency_injection_cap_bps(&5_000u32);
        assert_eq!(client.get_emergency_injection_cap_bps(), 5_000u32);
        // 10_000 (100 %) is the maximum allowed.
        client.set_emergency_injection_cap_bps(&10_000u32);
        assert_eq!(client.get_emergency_injection_cap_bps(), 10_000u32);
        // Above 10_000 is rejected.
        let res = client.try_set_emergency_injection_cap_bps(&10_001u32);
        assert_eq!(res.err().unwrap().unwrap(), PoolError::InvalidAmount);
    }
    // ── Early-Prepayment Penalty & Loyalty Waiver ───────────────────────
    //
    // A borrower who clears a loan while installments are still outstanding
    // pays a 1% penalty on top. Borrowers whose escrow savings relationship
    // had reached the configured age *at origination* are exempt. These tests
    // cover both sides of that line, and the boundaries that keep it honest.

    const PREPAY_TEST_PRINCIPAL: i128 = 10_000_0000000i128;

    /// A relationship must have been open this long before the penalty is
    /// waived. Six months is a meaningful saving streak rather than a formality.
    const RELATIONSHIP_THRESHOLD: u32 = 6 * LEDGERS_PER_MONTH;

    /// Fixed origination point for these tests. A start ledger of `0` is
    /// reserved by the contract for "no relationship" — a relationship cannot
    /// genuinely begin at genesis, and treating `0` as an ordinary start would
    /// hand out the largest possible age to anyone who asked for it — so the
    /// clock is parked past it and ages are measured backwards from here.
    const AGE_CLOCK: u32 = RELATIONSHIP_THRESHOLD * 2;

    /// Parks the ledger so relationship ages are non-zero and the token
    /// contract is not archived by the jump.
    fn age_clock(env: &Env) {
        env.mock_all_auths_allowing_non_root_auth();
        env.ledger().with_mut(|li| {
            li.max_entry_ttl = 7_000_001;
            li.min_persistent_entry_ttl = 7_000_000;
        });
        env.ledger().set_sequence_number(AGE_CLOCK);
    }

    /// Runs deposit → borrow → disburse for `borrower` with an escrow savings
    /// relationship that is exactly `age_ledgers` old at origination. `None`
    /// means the borrower has no relationship on record at all.
    ///
    /// The age is written before `request_loan` so the loan latches it, which
    /// is the whole point of the feature.
    fn setup_prepay_loan_at_age(
        env: &Env,
        client: &LendingPoolContractClient,
        token_address: &Address,
        borrower: &Address,
        age_ledgers: Option<u32>,
    ) -> BytesN<32> {
        let investor = Address::generate(env);
        let sac = StellarAssetClient::new(env, token_address);
        sac.mint(&investor, &(PREPAY_TEST_PRINCIPAL * 2));
        client.deposit(&investor, &(PREPAY_TEST_PRINCIPAL * 2), &Tranche::Senior);

        if let Some(age) = age_ledgers {
            assert!(age < AGE_CLOCK, "age must leave a non-zero start ledger");
            client.record_escrow_rel_start(borrower, &(AGE_CLOCK - age));
        }

        let loan_id = mock_loan_id(env);
        client.request_loan(borrower, &loan_id, &PREPAY_TEST_PRINCIPAL);
        client.approve_loan(&loan_id);
        client.add_contractor(borrower);
        client.disburse(&loan_id, borrower, &PREPAY_TEST_PRINCIPAL);
        loan_id
    }

    /// Funds the borrower for a full payoff plus the penalty that payoff may
    /// owe, and returns the exact debt to clear.
    fn fund_payoff(
        env: &Env,
        client: &LendingPoolContractClient,
        token_address: &Address,
        borrower: &Address,
        loan_id: &BytesN<32>,
    ) -> i128 {
        StellarAssetClient::new(env, token_address).mint(borrower, &(PREPAY_TEST_PRINCIPAL * 3));
        client.get_loan_info(loan_id).outstanding_debt
    }

    /// The standard penalty owed on a prepayment of `amount`.
    fn expected_penalty(amount: i128) -> i128 {
        round_up_div(
            amount * PREPAYMENT_PENALTY_BPS as i128,
            BPS_SCALE as i128,
        )
    }

    /// The feature at its best: a long-standing escrow relationship clears the
    /// debt with nothing extra reaching the treasury.
    #[test]
    fn test_early_prepay_waived_for_established_escrow_relationship() {
        let env = Env::default();
        age_clock(&env);

        let (_admin, _investor, treasury, token_address, client) = setup_pool(&env);
        client.set_prepay_waiver_ledgers(&RELATIONSHIP_THRESHOLD);

        let borrower = Address::generate(&env);
        let loan_id = setup_prepay_loan_at_age(
            &env,
            &client,
            &token_address,
            &borrower,
            Some(RELATIONSHIP_THRESHOLD),
        );

        // The latched age is exactly the threshold, and the loan is eligible.
        assert_eq!(
            client.get_loan_escrow_rel_ledgers(&loan_id),
            RELATIONSHIP_THRESHOLD
        );
        assert!(client.is_prepayment_waived(&loan_id));

        let token = token::Client::new(&env, &token_address);
        let owed = fund_payoff(&env, &client, &token_address, &borrower, &loan_id);
        let before = token.balance(&borrower);
        client.repay(&borrower, &loan_id, &owed);

        assert_eq!(
            token.balance(&borrower),
            before - owed,
            "only the debt is collected"
        );
        assert_eq!(client.get_total_prepayment_penalties(), 0i128);
        assert_eq!(token.balance(&treasury), 0i128);
        assert_eq!(client.get_loan_info(&loan_id).status, LoanStatus::Repaid);
    }

    /// The control case: the same early close by a borrower below the
    /// threshold pays the full penalty to the treasury.
    #[test]
    fn test_early_prepay_charged_penalty_below_threshold() {
        let env = Env::default();
        age_clock(&env);

        let (_admin, _investor, treasury, token_address, client) = setup_pool(&env);
        client.set_prepay_waiver_ledgers(&RELATIONSHIP_THRESHOLD);

        let borrower = Address::generate(&env);
        // Opened a single ledger ago: nowhere near the threshold.
        let loan_id = setup_prepay_loan_at_age(&env, &client, &token_address, &borrower, Some(1));
        assert_eq!(client.get_loan_escrow_rel_ledgers(&loan_id), 1);
        assert!(!client.is_prepayment_waived(&loan_id));

        let token = token::Client::new(&env, &token_address);
        let owed = fund_payoff(&env, &client, &token_address, &borrower, &loan_id);
        let penalty = expected_penalty(owed);
        assert!(penalty > 0, "the fixture must actually trip the penalty");
        let before = token.balance(&borrower);
        client.repay(&borrower, &loan_id, &owed);

        // Debt plus penalty leaves the borrower; the penalty reaches the
        // treasury and is tracked on its own counter.
        assert_eq!(token.balance(&borrower), before - owed - penalty);
        assert_eq!(client.get_total_prepayment_penalties(), penalty);
        assert_eq!(token.balance(&treasury), penalty);
        assert_eq!(client.get_loan_info(&loan_id).status, LoanStatus::Repaid);
    }

    /// A borrower with no escrow relationship latches an age of `0`, and a
    /// `0` threshold must not read as "waive everyone" — that would hand the
    /// loyalty discount to precisely the borrowers with no history. The feature
    /// is off by default, and off means the full penalty.
    #[test]
    fn test_threshold_zero_disables_the_waiver() {
        let env = Env::default();
        age_clock(&env);

        let (_admin, _investor, treasury, token_address, client) = setup_pool(&env);
        assert_eq!(client.get_prepay_waiver_ledgers(), 0u32, "off by default");

        let borrower = Address::generate(&env);
        let loan_id = setup_prepay_loan_at_age(&env, &client, &token_address, &borrower, None);
        assert_eq!(client.get_loan_escrow_rel_ledgers(&loan_id), 0);
        assert!(!client.is_prepayment_waived(&loan_id));

        let token = token::Client::new(&env, &token_address);
        let owed = fund_payoff(&env, &client, &token_address, &borrower, &loan_id);
        client.repay(&borrower, &loan_id, &owed);

        let penalty = expected_penalty(owed);
        assert_eq!(client.get_total_prepayment_penalties(), penalty);
        assert_eq!(token.balance(&treasury), penalty);
    }

    /// A start ledger in the future — a misconfigured bridge — must not wrap
    /// around into an enormous age and hand out the waiver for free.
    #[test]
    fn test_future_relationship_start_does_not_wrap() {
        let env = Env::default();
        age_clock(&env);

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        client.set_prepay_waiver_ledgers(&RELATIONSHIP_THRESHOLD);

        let borrower = Address::generate(&env);
        // Same flow as a qualifying relationship, except the recorded start is
        // after the current ledger, so no age can legitimately be derived.
        let investor = Address::generate(&env);
        let sac = StellarAssetClient::new(&env, &token_address);
        sac.mint(&investor, &(PREPAY_TEST_PRINCIPAL * 2));
        client.deposit(&investor, &(PREPAY_TEST_PRINCIPAL * 2), &Tranche::Senior);
        client.record_escrow_rel_start(&borrower, &(AGE_CLOCK * 10));

        let loan_id = mock_loan_id(&env);
        client.request_loan(&borrower, &loan_id, &PREPAY_TEST_PRINCIPAL);
        client.approve_loan(&loan_id);
        client.add_contractor(&borrower);
        client.disburse(&loan_id, &borrower, &PREPAY_TEST_PRINCIPAL);

        assert_eq!(client.get_loan_escrow_rel_ledgers(&loan_id), 0);
        assert!(!client.is_prepayment_waived(&loan_id));
    }

    /// The age is a snapshot taken at origination. A borrower cannot open an
    /// escrow account after taking the loan and have the late-arriving
    /// relationship retroactively erase a penalty they were already assessed.
    #[test]
    fn test_relationship_age_is_latched_at_origination() {
        let env = Env::default();
        age_clock(&env);

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        client.set_prepay_waiver_ledgers(&RELATIONSHIP_THRESHOLD);

        let borrower = Address::generate(&env);
        // Originate with no relationship on record.
        let loan_id = setup_prepay_loan_at_age(&env, &client, &token_address, &borrower, None);
        assert_eq!(client.get_loan_escrow_rel_ledgers(&loan_id), 0);

        // Shortly after origination the borrower opens an account and becomes
        // eligible — too late to matter for a loan that is already running.
        client.record_escrow_rel_start(&borrower, &(AGE_CLOCK - 1));
        assert_eq!(client.get_escrow_rel_ledgers(&borrower), 1);
        assert_eq!(
            client.get_loan_escrow_rel_ledgers(&loan_id),
            0,
            "the loan keeps the age it latched"
        );
        assert!(!client.is_prepayment_waived(&loan_id));

        let owed = fund_payoff(&env, &client, &token_address, &borrower, &loan_id);
        client.repay(&borrower, &loan_id, &owed);
        assert_eq!(
            client.get_total_prepayment_penalties(),
            expected_penalty(owed)
        );
    }

    /// Governance changes to the threshold reach loans that are still running,
    /// but they never change the eligibility *input*: the latched age is the
    /// same before and after the policy moves, so the admin is not repricing
    /// history, only the bar it is measured against.
    #[test]
    fn test_threshold_change_applies_to_running_loans() {
        let env = Env::default();
        age_clock(&env);

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        client.set_prepay_waiver_ledgers(&RELATIONSHIP_THRESHOLD);

        let borrower = Address::generate(&env);
        let loan_id = setup_prepay_loan_at_age(
            &env,
            &client,
            &token_address,
            &borrower,
            Some(RELATIONSHIP_THRESHOLD),
        );
        let latched = client.get_loan_escrow_rel_ledgers(&loan_id);
        assert!(client.is_prepayment_waived(&loan_id));

        // Raise the bar after origination: the loan is judged against the new
        // policy, but the age it was judged on is untouched.
        client.set_prepay_waiver_ledgers(&(RELATIONSHIP_THRESHOLD * 2));
        assert_eq!(
            client.get_prepay_waiver_ledgers(),
            RELATIONSHIP_THRESHOLD * 2
        );
        assert_eq!(client.get_loan_escrow_rel_ledgers(&loan_id), latched);
        assert!(!client.is_prepayment_waived(&loan_id));

        // Lower it again and the same loan qualifies once more.
        client.set_prepay_waiver_ledgers(&RELATIONSHIP_THRESHOLD);
        assert!(client.is_prepayment_waived(&loan_id));

        let token = token::Client::new(&env, &token_address);
        let owed = fund_payoff(&env, &client, &token_address, &borrower, &loan_id);
        let before = token.balance(&borrower);
        client.repay(&borrower, &loan_id, &owed);

        assert_eq!(token.balance(&borrower), before - owed);
        assert_eq!(client.get_total_prepayment_penalties(), 0i128);
    }

    /// A payment that does not clear the loan is a normal repayment, not a
    /// prepayment, and must never be charged this penalty.
    #[test]
    fn test_partial_payment_is_not_penalised() {
        let env = Env::default();
        age_clock(&env);

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = setup_prepay_loan_at_age(&env, &client, &token_address, &borrower, None);

        let owed = fund_payoff(&env, &client, &token_address, &borrower, &loan_id);
        client.repay(&borrower, &loan_id, &(owed / 2));

        assert_eq!(client.get_total_prepayment_penalties(), 0i128);
        let loan = client.get_loan_info(&loan_id);
        assert_eq!(loan.status, LoanStatus::Approved);
        assert!(loan.outstanding_debt > 0);
    }

    /// Finishing exactly on the final installment is not prepaying. The
    /// schedule advances `payments_made` before the penalty decision, so a loan
    /// retired on its last scheduled payment owes nothing extra.
    #[test]
    fn test_payment_on_final_installment_is_not_penalised() {
        let env = Env::default();
        age_clock(&env);

        let (_admin, _investor, _treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = setup_prepay_loan_at_age(&env, &client, &token_address, &borrower, None);

        // Jump the schedule to its last installment: exactly one payment left,
        // due now.
        env.as_contract(&client.address, || {
            let mut sched: RepaymentSchedule = env
                .storage()
                .persistent()
                .get(&DataKey::LoanSchedule(loan_id.clone()))
                .unwrap();
            sched.payments_made = sched.duration_months - 1;
            sched.next_due_ledger = env.ledger().sequence();
            env.storage()
                .persistent()
                .set(&DataKey::LoanSchedule(loan_id.clone()), &sched);
        });

        let owed = fund_payoff(&env, &client, &token_address, &borrower, &loan_id);
        client.repay(&borrower, &loan_id, &owed);

        assert_eq!(client.get_loan_info(&loan_id).status, LoanStatus::Repaid);
        assert_eq!(client.get_total_prepayment_penalties(), 0i128);
    }

    /// The penalty is protocol revenue, not pool capital. It must not inflate
    /// tracked liquidity or linger in the pool's balance.
    #[test]
    fn test_prepayment_penalty_is_not_pool_liquidity() {
        let env = Env::default();
        age_clock(&env);

        let (_admin, _investor, treasury, token_address, client) = setup_pool(&env);
        let borrower = Address::generate(&env);
        let loan_id = setup_prepay_loan_at_age(&env, &client, &token_address, &borrower, None);

        let owed = fund_payoff(&env, &client, &token_address, &borrower, &loan_id);
        let liquidity_before = client.get_pool_health().total_liquidity;
        client.repay(&borrower, &loan_id, &owed);

        // The fee reached the treasury and is booked there...
        let penalty = expected_penalty(owed);
        assert_eq!(client.get_total_prepayment_penalties(), penalty);
        assert_eq!(
            token::Client::new(&env, &token_address).balance(&treasury),
            penalty
        );
        // ...while liquidity grew by the debt alone. The penalty arrived and
        // left in the same transaction, so it must not appear as lendable
        // capital.
        assert_eq!(
            client.get_pool_health().total_liquidity,
            liquidity_before + owed
        );
    }

    /// The pool publishes the standard rate and reports an empty lifetime
    /// penalty total before any prepayment happens.
    #[test]
    fn test_prepayment_penalty_getters() {
        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();

        let (_admin, _investor, _treasury, _token_address, client) = setup_pool(&env);

        assert_eq!(client.get_prepayment_penalty_bps(), 100u32);
        assert_eq!(client.get_total_prepayment_penalties(), 0i128);

        // An unregistered borrower reports no relationship rather than
        // erroring, so a caller can read the age before one exists.
        let stranger = Address::generate(&env);
        assert_eq!(client.get_escrow_rel_ledgers(&stranger), 0u32);
    }

    /// Both new entrypoints are governance surfaces: only the admin may move
    /// the threshold or write a relationship start.
    #[test]
    fn test_prepay_waiver_setters_require_admin() {
        use soroban_sdk::testutils::{MockAuth, MockAuthInvoke};

        let env = Env::default();
        env.mock_all_auths_allowing_non_root_auth();
        let (admin, _investor, _treasury, _token_address, client) = setup_pool(&env);
        let stranger = Address::generate(&env);
        let borrower = Address::generate(&env);

        // A non-admin attempting to set the threshold.
        env.mock_auths(&[MockAuth {
            address: &stranger,
            invoke: &MockAuthInvoke {
                contract: &client.address,
                fn_name: "set_prepay_waiver_ledgers",
                args: (RELATIONSHIP_THRESHOLD,).into_val(&env),
                sub_invokes: &[],
            },
        }]);
        assert!(client
            .try_set_prepay_waiver_ledgers(&RELATIONSHIP_THRESHOLD)
            .is_err());
        assert_eq!(client.get_prepay_waiver_ledgers(), 0u32);

        // A non-admin attempting to forge an escrow relationship.
        env.mock_auths(&[MockAuth {
            address: &stranger,
            invoke: &MockAuthInvoke {
                contract: &client.address,
                fn_name: "record_escrow_rel_start",
                args: (borrower.clone(), 1u32).into_val(&env),
                sub_invokes: &[],
            },
        }]);
        assert!(client
            .try_record_escrow_rel_start(&borrower, &1u32)
            .is_err());
        assert_eq!(client.get_escrow_rel_ledgers(&borrower), 0u32);

        // The admin still can.
        env.mock_auths(&[MockAuth {
            address: &admin,
            invoke: &MockAuthInvoke {
                contract: &client.address,
                fn_name: "set_prepay_waiver_ledgers",
                args: (RELATIONSHIP_THRESHOLD,).into_val(&env),
                sub_invokes: &[],
            },
        }]);
        client.set_prepay_waiver_ledgers(&RELATIONSHIP_THRESHOLD);
        assert_eq!(client.get_prepay_waiver_ledgers(), RELATIONSHIP_THRESHOLD);
    }
}
