// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for pegging the base borrow rate to a benchmark rate feed.

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup, Pool};
use oracle_price::{AggregationConfig, OraclePriceContract, OraclePriceContractClient};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, BytesN, Env,
};

const UNIT: i128 = 1_0000000;
/// The pool's manual rate, set at initialization in `setup`.
const MANUAL_RATE: u32 = 800;
const BENCHMARK_BPS: i128 = 450;
const SPREAD: u32 = 200;
const MAX_STALENESS: u32 = 100;

fn benchmark_oracle(env: &Env, rate_bps: i128) -> OraclePriceContractClient<'_> {
    benchmark_oracle_with_reporter(env, rate_bps).0
}

fn benchmark_oracle_with_reporter(
    env: &Env,
    rate_bps: i128,
) -> (OraclePriceContractClient<'_>, Address) {
    let oracle = OraclePriceContractClient::new(env, &env.register(OraclePriceContract, ()));
    oracle.initialize(&Address::generate(env));
    oracle.set_aggregation_config(&AggregationConfig {
        min_quorum: 1,
        max_staleness_ledgers: MAX_STALENESS,
        max_deviation_bps: 10_000,
    });
    let reporter = Address::generate(env);
    oracle.add_reporter(&reporter);
    oracle.submit_price(&reporter, &rate_bps);
    (oracle, reporter)
}

fn new_loan_rate(env: &Env, pool: &Pool<'_>, seed: u8) -> u32 {
    let investor = funded(env, pool, 100_000 * UNIT);
    pool.client
        .deposit(&investor, &(100_000 * UNIT), &Tranche::Senior);
    let loan_id = BytesN::from_array(env, &[seed; 32]);
    pool.client
        .request_loan(&Address::generate(env), &loan_id, &(1_000 * UNIT));
    pool.client.get_loan_info(&loan_id).interest_rate_bps
}

#[test]
fn without_a_benchmark_the_manual_rate_applies() {
    let env = Env::default();
    let pool = setup(&env);
    assert_eq!(pool.client.get_benchmark_rate_config(), None);
    assert_eq!(pool.client.get_base_borrow_rate(), MANUAL_RATE);
    assert_eq!(new_loan_rate(&env, &pool, 1), MANUAL_RATE);
}

#[test]
fn a_fresh_benchmark_sets_the_rate_to_benchmark_plus_spread() {
    let env = Env::default();
    let pool = setup(&env);
    let oracle = benchmark_oracle(&env, BENCHMARK_BPS);
    pool.client
        .set_benchmark_rate_oracle(&oracle.address, &SPREAD);

    let pegged = BENCHMARK_BPS as u32 + SPREAD;
    assert_eq!(pool.client.get_base_borrow_rate(), pegged);
    assert_eq!(new_loan_rate(&env, &pool, 1), pegged);
    assert_eq!(
        pool.client.get_benchmark_rate_config(),
        Some((oracle.address.clone(), SPREAD))
    );
}

#[test]
fn a_new_benchmark_print_is_reflected_on_the_next_read() {
    let env = Env::default();
    let pool = setup(&env);
    let (oracle, reporter) = benchmark_oracle_with_reporter(&env, BENCHMARK_BPS);
    pool.client
        .set_benchmark_rate_oracle(&oracle.address, &SPREAD);
    assert_eq!(
        pool.client.get_base_borrow_rate(),
        BENCHMARK_BPS as u32 + SPREAD
    );

    oracle.submit_price(&reporter, &500);
    assert_eq!(pool.client.get_base_borrow_rate(), 500 + SPREAD);
}

#[test]
fn a_stale_benchmark_falls_back_to_the_manual_rate() {
    let env = Env::default();
    let pool = setup(&env);
    let oracle = benchmark_oracle(&env, BENCHMARK_BPS);
    pool.client
        .set_benchmark_rate_oracle(&oracle.address, &SPREAD);

    env.ledger()
        .set_sequence_number(env.ledger().sequence() + MAX_STALENESS + 1);
    assert_eq!(pool.client.get_base_borrow_rate(), MANUAL_RATE);
    // Loan requests are not blocked; they price at the manual rate.
    assert_eq!(new_loan_rate(&env, &pool, 1), MANUAL_RATE);
}

#[test]
fn an_unreachable_benchmark_falls_back_to_the_manual_rate() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client
        .set_benchmark_rate_oracle(&Address::generate(&env), &SPREAD);
    assert_eq!(pool.client.get_base_borrow_rate(), MANUAL_RATE);
}

#[test]
fn a_spread_change_takes_effect_immediately() {
    let env = Env::default();
    let pool = setup(&env);
    let oracle = benchmark_oracle(&env, BENCHMARK_BPS);
    pool.client
        .set_benchmark_rate_oracle(&oracle.address, &SPREAD);
    assert_eq!(
        pool.client.get_base_borrow_rate(),
        BENCHMARK_BPS as u32 + SPREAD
    );

    pool.client.set_benchmark_spread(&350u32);
    assert_eq!(
        pool.client.get_base_borrow_rate(),
        BENCHMARK_BPS as u32 + 350
    );
    assert_eq!(new_loan_rate(&env, &pool, 1), BENCHMARK_BPS as u32 + 350);
}

#[test]
fn clearing_the_benchmark_restores_the_manual_rate() {
    let env = Env::default();
    let pool = setup(&env);
    let oracle = benchmark_oracle(&env, BENCHMARK_BPS);
    pool.client
        .set_benchmark_rate_oracle(&oracle.address, &SPREAD);
    pool.client.clear_benchmark_rate_oracle();
    assert_eq!(pool.client.get_benchmark_rate_config(), None);
    assert_eq!(pool.client.get_base_borrow_rate(), MANUAL_RATE);
}
