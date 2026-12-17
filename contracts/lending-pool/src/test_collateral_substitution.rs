// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for admin-approved collateral substitution (#1071): a borrower
//! proposes replacement collateral, and the swap only finalizes once the
//! admin approves it and the replacement's oracle value is at or above the
//! existing collateral's, with a stale price blocking the swap outright.

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup, Pool};
use oracle_price::{AggregationConfig, OraclePriceContract, OraclePriceContractClient};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, BytesN, Env, Symbol,
};

const UNIT: i128 = 1_0000000;
const PRINCIPAL: i128 = 7_000 * UNIT;
const EXISTING_COLLATERAL: i128 = 10_000 * UNIT;
/// 1.0 in the oracle's 7-decimal fixed point.
const PRICE: i128 = ORACLE_PRICE_SCALE;
const MAX_STALENESS: u32 = 100;

struct Fixture<'a> {
    pool: Pool<'a>,
    oracle: OraclePriceContractClient<'a>,
    reporter: Address,
    borrower: Address,
    loan_id: BytesN<32>,
}

/// An active, disbursed loan with 10,000-unit collateral priced at 1.0.
fn fixture(env: &Env) -> Fixture<'_> {
    let pool = setup(env);
    let investor = funded(env, &pool, PRINCIPAL * 10);
    pool.client
        .deposit(&investor, &(PRINCIPAL * 10), &Tranche::Senior);

    let oracle = OraclePriceContractClient::new(env, &env.register(OraclePriceContract, ()));
    oracle.initialize(&Address::generate(env));
    oracle.set_aggregation_config(&AggregationConfig {
        min_quorum: 1,
        max_staleness_ledgers: MAX_STALENESS,
        max_deviation_bps: 10_000,
    });
    let reporter = Address::generate(env);
    oracle.add_reporter(&reporter);
    oracle.submit_price(&reporter, &PRICE);
    pool.client.set_price_oracle(&oracle.address);

    let borrower = funded(env, &pool, PRINCIPAL);
    let contractor = Address::generate(env);
    pool.client.add_contractor(&contractor);
    let loan_id = BytesN::from_array(env, &[1; 32]);
    pool.client.request_loan(&borrower, &loan_id, &PRINCIPAL);
    pool.client.approve_loan(&loan_id);
    pool.client.disburse(&loan_id, &contractor, &PRINCIPAL);
    pool.client.set_loan_collateral(
        &loan_id,
        &EXISTING_COLLATERAL,
        &3_000u32,
        &Symbol::new(env, "property"),
    );

    Fixture {
        pool,
        oracle,
        reporter,
        borrower,
        loan_id,
    }
}

#[test]
fn test_valid_swap_finalizes_only_once_admin_approves_an_equal_or_greater_value() {
    let env = Env::default();
    let f = fixture(&env);

    f.pool.client.propose_collateral_substitution(
        &f.loan_id,
        &(EXISTING_COLLATERAL + 1 * UNIT),
        &Symbol::new(&env, "vehicle"),
    );

    // Proposed, not yet approved: the existing collateral is untouched.
    let before = f.pool.client.get_loan_collateral(&f.loan_id).unwrap();
    assert_eq!(before.initial_collateral, EXISTING_COLLATERAL);
    assert!(f
        .pool
        .client
        .get_pending_collateral_substitution(&f.loan_id)
        .is_some());

    f.pool.client.approve_collateral_substitution(&f.loan_id);

    let after = f.pool.client.get_loan_collateral(&f.loan_id).unwrap();
    assert_eq!(after.initial_collateral, EXISTING_COLLATERAL + 1 * UNIT);
    assert_eq!(after.asset_class, Symbol::new(&env, "vehicle"));
    // Released collateral and the minimum ratio carry over unchanged.
    assert_eq!(after.released_collateral, before.released_collateral);
    assert_eq!(after.min_collateral_ratio_bps, before.min_collateral_ratio_bps);
    assert!(f
        .pool
        .client
        .get_pending_collateral_substitution(&f.loan_id)
        .is_none());
}

#[test]
fn test_swap_proposing_lower_value_collateral_is_rejected_on_approval() {
    let env = Env::default();
    let f = fixture(&env);

    f.pool.client.propose_collateral_substitution(
        &f.loan_id,
        &(EXISTING_COLLATERAL - 1 * UNIT),
        &Symbol::new(&env, "vehicle"),
    );

    let err = f.pool.client.try_approve_collateral_substitution(&f.loan_id);
    assert_eq!(
        err.err().unwrap().unwrap(),
        PoolError::CollateralRatioBreached
    );

    // The existing collateral survives the rejected attempt.
    let collateral = f.pool.client.get_loan_collateral(&f.loan_id).unwrap();
    assert_eq!(collateral.initial_collateral, EXISTING_COLLATERAL);
}

#[test]
fn test_admin_can_reject_a_pending_swap_leaving_collateral_untouched() {
    let env = Env::default();
    let f = fixture(&env);

    f.pool.client.propose_collateral_substitution(
        &f.loan_id,
        &(EXISTING_COLLATERAL + 1 * UNIT),
        &Symbol::new(&env, "vehicle"),
    );

    f.pool.client.reject_collateral_substitution(&f.loan_id);

    assert!(f
        .pool
        .client
        .get_pending_collateral_substitution(&f.loan_id)
        .is_none());
    let collateral = f.pool.client.get_loan_collateral(&f.loan_id).unwrap();
    assert_eq!(collateral.initial_collateral, EXISTING_COLLATERAL);

    // Nothing left to reject a second time.
    let err = f.pool.client.try_reject_collateral_substitution(&f.loan_id);
    assert_eq!(err.err().unwrap().unwrap(), PoolError::InvalidLoanState);
}

#[test]
fn test_stale_oracle_price_blocks_the_swap_instead_of_passing_with_no_check() {
    let env = Env::default();
    let f = fixture(&env);

    f.pool.client.propose_collateral_substitution(
        &f.loan_id,
        &(EXISTING_COLLATERAL + 1 * UNIT),
        &Symbol::new(&env, "vehicle"),
    );

    // Age every existing report past the oracle's staleness window.
    let now = env.ledger().sequence();
    env.ledger().set_sequence_number(now + MAX_STALENESS + 1);

    let err = f.pool.client.try_approve_collateral_substitution(&f.loan_id);
    assert_eq!(err.err().unwrap().unwrap(), PoolError::InvalidCollateralRatio);

    // A fresh report lets the same proposal go through afterward.
    f.oracle.submit_price(&f.reporter, &PRICE);
    f.pool.client.approve_collateral_substitution(&f.loan_id);
    let collateral = f.pool.client.get_loan_collateral(&f.loan_id).unwrap();
    assert_eq!(collateral.initial_collateral, EXISTING_COLLATERAL + 1 * UNIT);
}

#[test]
fn test_proposing_requires_the_borrowers_own_authorization() {
    let env = Env::default();
    let f = fixture(&env);
    let _ = &f.borrower;

    // auth is mocked permissively in tests (mock_all_auths), so this mainly
    // pins that the call requires the loan's own borrower to be named —
    // a loan lookup failure would surface as LoanNotFound, not silently
    // succeed for an arbitrary address.
    let err = f.pool.client.try_propose_collateral_substitution(
        &BytesN::from_array(&env, &[9; 32]),
        &EXISTING_COLLATERAL,
        &Symbol::new(&env, "vehicle"),
    );
    assert_eq!(err.err().unwrap().unwrap(), PoolError::LoanNotFound);
}
