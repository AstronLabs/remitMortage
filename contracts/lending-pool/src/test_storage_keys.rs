// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Storage key collision test for the `lending-pool` contract.
//!
//! Lists every storage key variant and fails if two of them serialize to the
//! same key, or if a variant is added to a key enum without being listed here.
//! See `storage_key_check.rs` (workspace `contracts/` directory) for the checks.

#![cfg(test)]
#![allow(unused_imports, unused_variables)]

use crate::storage_key_check::{assert_storage_keys, key_cases};
use crate::co_borrower::CoBorrowerKey;
use crate::cooling_off::CoolingOffKey;
use crate::cost_basis::CostBasisKey;
use crate::deprecation::DeprecationKey;
use crate::batched_migration::MigrationKey;
use crate::early_exit_fee::EarlyExitKey;
use crate::first_loss_reserve::FirstLossReserveKey;
use crate::grace_cap::GraceCapKey;
use crate::hardship_extension::HardshipExtensionKey;
use crate::liquidity_reserve::ReserveKey;
use crate::pause_reason::PauseReasonKey;
use crate::referral::ReferralKey;
use crate::servicing_transfer::ServicingKey;
use crate::loan_standing::LoanStandingKey;
use crate::loan_bundle::LoanBundleKey;
use crate::credit_line_redraw::CreditLineTermKey;
use crate::rate_tier::RateTierKey;
use crate::benchmark_rate::BenchmarkKey;
use crate::term_yield::TermYieldKey;
use crate::types::{DataKey, FeatureKey, PauseGroup, Tranche};
use soroban_sdk::{testutils::Address as _, Address, BytesN, Env, Symbol};

#[test]
fn test_storage_keys_do_not_collide() {
    let env = Env::default();
    let a = Address::generate(&env);
    let b = Address::generate(&env);
    let sym = Symbol::new(&env, "sample");
    let id = BytesN::from_array(&env, &[7u8; 32]);

    let mut cases = key_cases!(&env, DataKey;
        Config,
        Investor(a.clone()),
        DebtBalance(a.clone(), Tranche::Senior),
        DebtTotalSupply(Tranche::Senior),
        TotalLiquidity,
        Loan(id.clone()),
        LoanSchedule(id.clone()),
        LoanCount,
        SeniorTranche,
        JuniorTranche,
        TotalRepaidInterest,
        TotalDefaultedLoss,
        DefaultedLoanCount,
        ActiveLoanCommitments,
        TotalDeposited,
        Version,
        PendingUpgrade,
        UpgradeDelay,
        Paused,
        PendingAdmin,
        TotalWithdrawalFees,
        EscrowRelationshipStart(a.clone()),
        TotalPrepaymentPenalties,
        ApplicationFee(id.clone()),
        TotalApplicationFees,
        TotalProtocolFees,
        VerificationRegistry,
        InsurancePool,
        TotalInsurancePremiums,
        DailyBorrowLimit,
        DailyBorrowed(7u32),
        GracePeriodLedgers,
        DailyPenaltyBps,
        Whitelist(a.clone()),
        ReentrancyGuard,
        RestructureProposal(id.clone()),
        MultisigValidator,
        HalvingInterval,
        LastHalvingLedger,
        HalvingEpoch,
        BorrowerLifetimeInterest(a.clone()),
        BorrowerActiveLoans(a.clone()),
        LoanRebateClaimed(id.clone()),
        LoanCollateral(id.clone()),
        LoanSymbolMap(sym.clone()),
        LoanAssumption(id.clone()),
        PayoffQuote(id.clone()),
    );
    cases.extend(key_cases!(&env, FeatureKey;
        WaterfallOrder,
        InvestorLastDeposit(a.clone()),
        InvestorLastActivity(a.clone()),
        RefinanceRateLock(id.clone()),
        RefinanceFeeConfig,
        GovernanceContract,
        TotalEmergencyInjected,
        KeeperRewardBps,
        KeeperRewardCap,
        BorrowerExposure(a.clone()),
        MaxBorrowerExposure,
        MaxBorrowerExposureBps,
        FunctionPaused(PauseGroup::Deposits),
        CreditLine(a.clone()),
        InvestorLockup(a.clone()),
        LockupBonusPool,
        LockupBonusFeeShareBps,
        LoanExtensionCount(id.clone()),
        MaxExtensionsPerLoan,
        MaxExtensionMonths,
        ExtensionFeeBps,
        LoanInterestOnly(id.clone()),
        MaxInterestOnlyMonths,
        TrancheDepositCap(Tranche::Senior),
        InvestorDepositCap,
        PendingTrancheCap(Tranche::Senior),
        PendingInvestorCap,
        DepositCapChangeDelay,
        LateFeeCapAbs,
        LateFeeCapBps,
        AssumptionFeeBps,
        YieldMode(a.clone()),
        AssetClassHaircut(sym.clone()),
        PendingHaircutChange(sym.clone()),
        HaircutChangeDelay,
        WindDownStatus,
        PendingWindDown,
        WindDownDelay,
        LoanOriginTerms(id.clone()),
        DailyRepaymentCap,
        BorrowerDailyRepaid(a.clone()),
        MaxInvestorTrancheShareBps,
        RateAdjustPeriodicCapBps,
        RateAdjustLifetimeCapBps,
        LateFeeLifetimeCapBps,
        LoanLateFeesCharged(id.clone()),
        WithdrawalGraceLedgers,
        InvestorDepositLots(a.clone()),
        LoanNoteHash(id.clone()),
    ));
    cases.extend(key_cases!(&env, ReserveKey;
        MinLiquidityReserveBps,
    ));
    cases.extend(key_cases!(&env, MigrationKey;
        State,
    ));
    cases.extend(key_cases!(&env, FirstLossReserveKey;
        ShareBps,
        Balance,
    ));
    cases.extend(key_cases!(&env, CoolingOffKey;
        CoolingOffLedgers,
        FirstDeposit(a.clone()),
    ));

    cases.extend(key_cases!(&env, PauseReasonKey;
        LastPauseReason,
    ));
    cases.extend(key_cases!(&env, ReferralKey;
        ReferralBps,
        Referrer(a.clone()),
    ));
    cases.extend(key_cases!(&env, ServicingKey;
        MaxServicingFeeIncreaseBps,
        Servicer(id.clone()),
        ServicerFeeBps(id.clone()),
    ));
    cases.extend(key_cases!(&env, EarlyExitKey;
        MinCommitmentLedgers,
        EarlyExitFeeBps,
        CommitmentLots(a.clone()),
        TotalEarlyExitFees,
    ));
    cases.extend(key_cases!(&env, TermYieldKey;
        Tiers,
        TermLots(a.clone()),
        BonusOwed(a.clone()),
    ));
    cases.extend(key_cases!(&env, CostBasisKey;
        LotCount(a.clone()),
        OpenCursor(a.clone()),
        Lot(a.clone(), 7u32),
    ));
    cases.extend(key_cases!(&env, CoBorrowerKey;
        CoBorrower(id.clone()),
        Accepted(id.clone(), a.clone()),
    ));
    cases.extend(key_cases!(&env, DeprecationKey;
        Notice(sym.clone()),
    ));
    cases.extend(key_cases!(&env, HardshipExtensionKey;
        Used(id.clone()),
        HardshipApproved(id.clone()),
    ));
    cases.extend(key_cases!(&env, GraceCapKey;
        LifetimeCap,
        LoanGraceCount(id.clone()),
    ));
    cases.extend(key_cases!(&env, LoanStandingKey;
        BorrowerLoanIds(a.clone()),
    ));
    cases.extend(key_cases!(&env, LoanBundleKey;
        LoanAssignee(id.clone()),
        LoanInBundle(id.clone()),
        Bundle(7u64),
        NextBundleId,
    ));
    cases.extend(key_cases!(&env, CreditLineTermKey;
        CreditLineMaturity(a.clone()),
    ));
    cases.extend(key_cases!(&env, RateTierKey;
        TierLadder,
        TierStreakThreshold,
        BorrowerTierLevel(a.clone()),
        OnTimeStreak(a.clone()),
    ));
    cases.extend(key_cases!(&env, BenchmarkKey;
        BenchmarkOracle,
        BenchmarkSpreadBps,
    ));

    let types_src = include_str!("types.rs");
    assert_storage_keys(
        "lending-pool",
        &[
            ("DataKey", types_src),
            ("FeatureKey", types_src),
            ("ReserveKey", include_str!("liquidity_reserve.rs")),
            ("MigrationKey", include_str!("batched_migration.rs")),
            ("FirstLossReserveKey", include_str!("first_loss_reserve.rs")),
            ("CoolingOffKey", include_str!("cooling_off.rs")),
            ("CostBasisKey", include_str!("cost_basis.rs")),
            ("CoBorrowerKey", include_str!("co_borrower.rs")),
            ("DeprecationKey", include_str!("deprecation.rs")),
            ("PauseReasonKey", include_str!("pause_reason.rs")),
            ("ReferralKey", include_str!("referral.rs")),
            ("ServicingKey", include_str!("servicing_transfer.rs")),
            ("HardshipExtensionKey", include_str!("hardship_extension.rs")),
            ("GraceCapKey", include_str!("grace_cap.rs")),
            ("EarlyExitKey", include_str!("early_exit_fee.rs")),
            ("TermYieldKey", include_str!("term_yield.rs")),
            ("LoanStandingKey", include_str!("loan_standing.rs")),
            ("LoanBundleKey", include_str!("loan_bundle.rs")),
            ("CreditLineTermKey", include_str!("credit_line_redraw.rs")),
            ("RateTierKey", include_str!("rate_tier.rs")),
            ("BenchmarkKey", include_str!("benchmark_rate.rs")),
        ],
        &cases,
    );
}
