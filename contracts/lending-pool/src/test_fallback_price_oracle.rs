// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for the fallback price oracle: a secondary source consulted only
//! when the primary's price is stale, itself required to be fresh, with
//! both sources stale still blocking the read rather than approving it.

#![cfg(test)]

use super::*;
use crate::test_support::{funded, has_event, setup, Pool};
use oracle_price::{AggregationConfig, OraclePriceContract, OraclePriceContractClient};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, BytesN, Env, Symbol,
};

const UNIT: i128 = 1_0000000;
const PRINCIPAL: i128 = 7_000 * UNIT;
const COLLATERAL: i128 = 10_000 * UNIT;
/// 1.0 in the oracle's 7-decimal fixed point.
const PRICE: i128 = ORACLE_PRICE_SCALE;
const MAX_STALENESS: u32 = 100;

fn new_oracle(env: &Env, price: i128) -> OraclePriceContractClient<'_> {
    let oracle = OraclePriceContractClient::new(env, &env.register(OraclePriceContract, ()));
    oracle.initialize(&Address::generate(env));
    oracle.set_aggregation_config(&AggregationConfig {
        min_quorum: 1,
        max_staleness_ledgers: MAX_STALENESS,
        max_deviation_bps: 10_000,
    });
    let reporter = Address::generate(env);
    oracle.add_reporter(&reporter);
    oracle.submit_price(&reporter, &price);
    oracle
}

struct Fixture<'a> {
    pool: Pool<'a>,
}

fn fixture(env: &Env) -> Fixture<'_> {
    let pool = setup(env);
    let investor = funded(env, &pool, PRINCIPAL * 10);
    pool.client
        .deposit(&investor, &(PRINCIPAL * 10), &Tranche::Senior);
    pool.client.set_max_ltv_bps(&8_000u32);
    Fixture { pool }
}

fn request(env: &Env, f: &Fixture<'_>, seed: u8) -> BytesN<32> {
    let borrower = funded(env, &f.pool, PRINCIPAL);
    let loan_id = BytesN::from_array(env, &[seed; 32]);
    f.pool.client.request_loan(&borrower, &loan_id, &PRINCIPAL);
    f.pool.client.set_loan_collateral(
        &loan_id,
        &COLLATERAL,
        &3_000u32,
        &Symbol::new(env, "property"),
    );
    loan_id
}

#[test]
fn test_primary_fresh_fallback_never_consulted() {
    let env = Env::default();
    let f = fixture(&env);
    let primary = new_oracle(&env, PRICE);
    f.pool.client.set_price_oracle(&primary.address);

    // A fallback that is not even a real oracle contract — if the pool ever
    // tried to consult it, the call would simply fail, but it must not be
    // attempted at all while the primary is fresh.
    let bogus_fallback = Address::generate(&env);
    f.pool.client.set_fallback_price_oracle(&bogus_fallback);

    let loan_id = request(&env, &f, 1);
    f.pool.client.approve_loan(&loan_id);
    assert!(!has_event(&env, "oracle_fb"));
}

#[test]
fn test_primary_stale_with_fresh_fallback() {
    let env = Env::default();
    let f = fixture(&env);
    let primary = new_oracle(&env, PRICE);
    f.pool.client.set_price_oracle(&primary.address);
    let fallback = new_oracle(&env, PRICE);
    f.pool.client.set_fallback_price_oracle(&fallback.address);

    // Age the primary's report past its staleness window; the fallback's
    // report is still fresh.
    let now = env.ledger().sequence();
    env.ledger().set_sequence_number(now + MAX_STALENESS + 1);

    let loan_id = request(&env, &f, 1);
    // Would be InvalidCollateralRatio without the fallback (see
    // test_max_ltv.rs's test_stale_oracle_price_is_rejected) — the fallback
    // makes this succeed instead.
    f.pool.client.approve_loan(&loan_id);
    assert!(has_event(&env, "oracle_fb"));
}

#[test]
fn test_both_sources_stale_still_blocks_the_read() {
    let env = Env::default();
    let f = fixture(&env);
    let primary = new_oracle(&env, PRICE);
    f.pool.client.set_price_oracle(&primary.address);
    let fallback = new_oracle(&env, PRICE);
    f.pool.client.set_fallback_price_oracle(&fallback.address);

    // Age both reports past their staleness window.
    let now = env.ledger().sequence();
    env.ledger().set_sequence_number(now + MAX_STALENESS + 1);

    let loan_id = request(&env, &f, 1);
    let err = f.pool.client.try_approve_loan(&loan_id);
    assert_eq!(
        err.err().unwrap().unwrap(),
        PoolError::InvalidCollateralRatio,
        "blocked, not silently approved, when both sources are stale"
    );
}

#[test]
fn test_no_fallback_configured_behaves_as_before() {
    let env = Env::default();
    let f = fixture(&env);
    let primary = new_oracle(&env, PRICE);
    f.pool.client.set_price_oracle(&primary.address);
    // No fallback configured at all.

    let now = env.ledger().sequence();
    env.ledger().set_sequence_number(now + MAX_STALENESS + 1);

    let loan_id = request(&env, &f, 1);
    let err = f.pool.client.try_approve_loan(&loan_id);
    assert_eq!(
        err.err().unwrap().unwrap(),
        PoolError::InvalidCollateralRatio
    );
}
