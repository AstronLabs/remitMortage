// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup, Pool};
use soroban_sdk::{testutils::Ledger as _, token::StellarAssetClient, vec, Env};

const UNIT: i128 = 1_0000000;
const FEE_BPS: u32 = 500;
const TERM_90: u32 = 100_000;
const TERM_180: u32 = 200_000;
const TERM_365: u32 = 400_000;
const RATE_90: u32 = 100;
const RATE_180: u32 = 250;
const RATE_365: u32 = 600;

fn tiers(env: &Env) -> Vec<YieldTier> {
    vec![
        env,
        YieldTier {
            term_ledgers: TERM_90,
            rate_bps: RATE_90,
        },
        YieldTier {
            term_ledgers: TERM_180,
            rate_bps: RATE_180,
        },
        YieldTier {
            term_ledgers: TERM_365,
            rate_bps: RATE_365,
        },
    ]
}

fn configured(env: &Env) -> Pool<'_> {
    let pool = setup(env);
    pool.client.set_early_exit_fee(&TERM_365, &FEE_BPS);
    pool.client.set_term_yield_tiers(&tiers(env));
    pool
}

/// Puts `amount` in the lockup bonus reserve, backed by real tokens.
fn fund_reserve(env: &Env, pool: &Pool<'_>, amount: i128) {
    StellarAssetClient::new(env, &pool.token).mint(&pool.client.address, &amount);
    env.as_contract(&pool.client.address, || {
        env.storage()
            .instance()
            .set(&FeatureKey::LockupBonusPool, &amount);
    });
}

fn advance(env: &Env, ledgers: u32) {
    env.ledger().with_mut(|li| li.sequence_number += ledgers);
}

/// Bonus a deposit earns over `elapsed` ledgers at `rate_bps`.
fn bonus(amount: i128, rate_bps: u32, elapsed: u32) -> i128 {
    amount * rate_bps as i128 * elapsed as i128 / (10_000 * LEDGERS_PER_YEAR as i128)
}

#[test]
fn each_tier_earns_its_own_rate_over_its_term() {
    for (term, rate) in [
        (TERM_90, RATE_90),
        (TERM_180, RATE_180),
        (TERM_365, RATE_365),
    ] {
        let env = Env::default();
        let pool = configured(&env);
        let investor = funded(&env, &pool, 1_000 * UNIT);
        pool.client
            .deposit_with_term(&investor, &(1_000 * UNIT), &Tranche::Senior, &term);
        assert_eq!(pool.client.get_term_rate_bps(&term), rate);

        advance(&env, term);
        assert_eq!(
            pool.client.get_pending_term_yield(&investor),
            bonus(1_000 * UNIT, rate, term)
        );
    }
}

#[test]
fn a_longer_term_pays_more_than_a_shorter_one_over_the_same_time() {
    let env = Env::default();
    let pool = configured(&env);
    let short = funded(&env, &pool, 1_000 * UNIT);
    let long = funded(&env, &pool, 1_000 * UNIT);
    pool.client
        .deposit_with_term(&short, &(1_000 * UNIT), &Tranche::Senior, &TERM_90);
    pool.client
        .deposit_with_term(&long, &(1_000 * UNIT), &Tranche::Senior, &TERM_365);

    advance(&env, TERM_90);
    assert!(pool.client.get_pending_term_yield(&long) > pool.client.get_pending_term_yield(&short));
}

#[test]
fn a_deposit_with_no_term_earns_only_the_base_rate() {
    let env = Env::default();
    let pool = configured(&env);
    let investor = funded(&env, &pool, 1_000 * UNIT);
    pool.client
        .deposit(&investor, &(1_000 * UNIT), &Tranche::Senior);

    advance(&env, TERM_365);
    assert_eq!(pool.client.get_pending_term_yield(&investor), 0);
    assert_eq!(pool.client.get_term_lots(&investor).len(), 0);
    assert_eq!(pool.client.get_term_rate_bps(&0), 0);
    assert_eq!(pool.client.get_term_rate_bps(&12_345), 0);
}

#[test]
fn the_rate_stays_at_the_original_tier_after_tiers_are_reconfigured() {
    let env = Env::default();
    let pool = configured(&env);
    let investor = funded(&env, &pool, 1_000 * UNIT);
    pool.client
        .deposit_with_term(&investor, &(1_000 * UNIT), &Tranche::Senior, &TERM_180);

    advance(&env, TERM_180 / 2);
    // Tiers are rewritten: the same term now pays more, then nothing at all.
    pool.client.set_term_yield_tiers(&vec![
        &env,
        YieldTier {
            term_ledgers: TERM_180,
            rate_bps: 1_500,
        },
    ]);
    advance(&env, TERM_180 / 2);
    assert_eq!(
        pool.client.get_pending_term_yield(&investor),
        bonus(1_000 * UNIT, RATE_180, TERM_180)
    );

    pool.client.set_term_yield_tiers(&Vec::new(&env));
    assert_eq!(
        pool.client.get_pending_term_yield(&investor),
        bonus(1_000 * UNIT, RATE_180, TERM_180)
    );
    assert_eq!(
        pool.client
            .get_term_lots(&investor)
            .get(0)
            .unwrap()
            .rate_bps,
        RATE_180
    );
}

#[test]
fn a_later_deposit_takes_the_tier_in_force_when_it_was_made() {
    let env = Env::default();
    let pool = configured(&env);
    let investor = funded(&env, &pool, 2_000 * UNIT);
    pool.client
        .deposit_with_term(&investor, &(1_000 * UNIT), &Tranche::Senior, &TERM_180);

    pool.client.set_term_yield_tiers(&vec![
        &env,
        YieldTier {
            term_ledgers: TERM_180,
            rate_bps: 900,
        },
    ]);
    pool.client
        .deposit_with_term(&investor, &(1_000 * UNIT), &Tranche::Senior, &TERM_180);

    let lots = pool.client.get_term_lots(&investor);
    assert_eq!(lots.get(0).unwrap().rate_bps, RATE_180);
    assert_eq!(lots.get(1).unwrap().rate_bps, 900);
}

#[test]
fn the_bonus_stops_when_the_term_ends() {
    let env = Env::default();
    let pool = configured(&env);
    let investor = funded(&env, &pool, 1_000 * UNIT);
    pool.client
        .deposit_with_term(&investor, &(1_000 * UNIT), &Tranche::Senior, &TERM_90);

    advance(&env, TERM_90 * 3);
    assert_eq!(
        pool.client.get_pending_term_yield(&investor),
        bonus(1_000 * UNIT, RATE_90, TERM_90)
    );
}

#[test]
fn claiming_pays_from_the_reserve_and_never_beyond_it() {
    let env = Env::default();
    let pool = configured(&env);
    let investor = funded(&env, &pool, 1_000 * UNIT);
    pool.client
        .deposit_with_term(&investor, &(1_000 * UNIT), &Tranche::Senior, &TERM_365);
    advance(&env, TERM_365);
    let owed = bonus(1_000 * UNIT, RATE_365, TERM_365);

    // An empty reserve pays nothing and the bonus stays owed.
    assert_eq!(pool.client.claim_term_yield(&investor), 0);
    assert_eq!(pool.client.get_pending_term_yield(&investor), owed);

    // A partly funded reserve pays what it has.
    fund_reserve(&env, &pool, owed / 2);
    let token = soroban_sdk::token::Client::new(&env, &pool.token);
    let before = token.balance(&investor);
    assert_eq!(pool.client.claim_term_yield(&investor), owed / 2);
    assert_eq!(token.balance(&investor) - before, owed / 2);
    assert_eq!(pool.client.get_lockup_bonus_pool(), 0);
    assert_eq!(
        pool.client.get_pending_term_yield(&investor),
        owed - owed / 2
    );
}

#[test]
fn leaving_early_pays_the_early_exit_fee_and_keeps_the_bonus_already_earned() {
    let env = Env::default();
    let pool = configured(&env);
    let investor = funded(&env, &pool, 1_000 * UNIT);
    pool.client
        .deposit_with_term(&investor, &(1_000 * UNIT), &Tranche::Senior, &TERM_180);

    advance(&env, TERM_180 / 2);
    let amount = 400 * UNIT;
    assert_eq!(
        pool.client.quote_early_exit_fee(&investor, &amount),
        amount * FEE_BPS as i128 / 10_000
    );
    pool.client.withdraw(&investor, &amount);
    assert_eq!(
        pool.client.get_total_early_exit_fees(),
        amount * FEE_BPS as i128 / 10_000
    );

    // The 600 left keeps earning at the original rate to the end of the term.
    advance(&env, TERM_180 / 2);
    let expected =
        bonus(1_000 * UNIT, RATE_180, TERM_180 / 2) + bonus(600 * UNIT, RATE_180, TERM_180 / 2);
    assert_eq!(pool.client.get_pending_term_yield(&investor), expected);
}

#[test]
fn leaving_after_the_term_pays_no_early_exit_fee() {
    let env = Env::default();
    let pool = configured(&env);
    let investor = funded(&env, &pool, 1_000 * UNIT);
    pool.client
        .deposit_with_term(&investor, &(1_000 * UNIT), &Tranche::Senior, &TERM_90);

    advance(&env, TERM_90);
    assert_eq!(
        pool.client.quote_early_exit_fee(&investor, &(1_000 * UNIT)),
        0
    );
}

#[test]
fn tier_configuration_is_validated() {
    let env = Env::default();
    let pool = setup(&env);
    let tier = |term_ledgers, rate_bps| YieldTier {
        term_ledgers,
        rate_bps,
    };

    assert_eq!(
        pool.client
            .try_set_term_yield_tiers(&vec![&env, tier(0, 100)]),
        Err(Ok(TermYieldError::InvalidTier))
    );
    assert_eq!(
        pool.client
            .try_set_term_yield_tiers(&vec![&env, tier(10, 2_001)]),
        Err(Ok(TermYieldError::RateTooHigh))
    );
    assert_eq!(
        pool.client
            .try_set_term_yield_tiers(&vec![&env, tier(20, 100), tier(10, 200)]),
        Err(Ok(TermYieldError::TiersNotOrdered))
    );
    assert_eq!(
        pool.client
            .try_set_term_yield_tiers(&vec![&env, tier(10, 200), tier(20, 100)]),
        Err(Ok(TermYieldError::TiersNotOrdered))
    );
    let mut too_many = Vec::new(&env);
    for i in 1..=(term_yield::MAX_TERM_TIERS + 1) {
        too_many.push_back(tier(i, 100));
    }
    assert_eq!(
        pool.client.try_set_term_yield_tiers(&too_many),
        Err(Ok(TermYieldError::TooManyTiers))
    );
}

#[test]
fn a_term_must_match_a_tier_and_an_early_exit_fee_must_be_set() {
    let env = Env::default();
    let pool = configured(&env);
    let investor = funded(&env, &pool, 1_000 * UNIT);
    // `deposit_with_term` returns the pool's error type, so the tier errors
    // come back as raw contract error codes.
    assert!(matches!(
        pool.client
            .try_deposit_with_term(&investor, &(500 * UNIT), &Tranche::Senior, &(TERM_90 + 1)),
        Err(Err(soroban_sdk::InvokeError::Contract(code))) if code == TermYieldError::UnknownTerm as u32
    ));

    pool.client.set_early_exit_fee(&0, &0);
    assert!(matches!(
        pool.client
            .try_deposit_with_term(&investor, &(500 * UNIT), &Tranche::Senior, &TERM_90),
        Err(Err(soroban_sdk::InvokeError::Contract(code))) if code == TermYieldError::EarlyExitFeeNotSet as u32
    ));
}
