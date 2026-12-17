// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! Tests for governance vote-weight decay on dormant investor positions.
//!
//! Decay is measured from an investor's most recent deposit, withdrawal or
//! claim. It reduces only `get_governance_vote_weight` and must never touch
//! the position's economic claim on principal or yield.

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup, Pool};
use soroban_sdk::{testutils::Ledger, Address, Env};

const UNIT: i128 = 1_0000000;
const POSITION: i128 = 1_000 * UNIT;

/// Pool with decay configured (100 ledgers grace, 1_000 ledgers of decay
/// down to a 20% floor) and an investor who deposited at ledger 0.
fn setup_decaying<'a>(env: &'a Env) -> (Pool<'a>, Address) {
    let pool = setup(env);
    pool.client
        .set_vote_weight_decay(&100u32, &1_000u32, &2_000u32);
    let investor = funded(env, &pool, 2_000 * UNIT);
    pool.client.deposit(&investor, &POSITION, &Tranche::Senior);
    (pool, investor)
}

// ── Configuration ───────────────────────────────────────────────────────

#[test]
fn test_decay_disabled_by_default_keeps_full_weight() {
    let env = Env::default();
    let pool = setup(&env);
    assert_eq!(pool.client.get_vote_weight_decay(), None);

    let investor = funded(&env, &pool, POSITION);
    pool.client.deposit(&investor, &POSITION, &Tranche::Senior);
    env.ledger().set_sequence_number(10_000_000);

    assert_eq!(
        pool.client.get_vote_weight_multiplier_bps(&investor),
        10_000
    );
    assert_eq!(pool.client.get_governance_vote_weight(&investor), POSITION);
}

#[test]
fn test_decay_config_reads_back_and_rejects_floor_above_full() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_vote_weight_decay(&10u32, &20u32, &3_000u32);
    assert_eq!(
        pool.client.get_vote_weight_decay(),
        Some(VoteWeightDecay {
            grace_ledgers: 10,
            decay_ledgers: 20,
            floor_bps: 3_000,
        })
    );
    assert_eq!(
        pool.client
            .try_set_vote_weight_decay(&10u32, &20u32, &10_001u32),
        Err(Ok(PoolError::InvalidAmount))
    );
}

#[test]
fn test_zero_decay_ledgers_disables_decay() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_vote_weight_decay(&0u32, &0u32, &0u32);
    let investor = funded(&env, &pool, POSITION);
    pool.client.deposit(&investor, &POSITION, &Tranche::Senior);
    env.ledger().set_sequence_number(1_000_000);
    assert_eq!(pool.client.get_governance_vote_weight(&investor), POSITION);
}

// ── Decay over a dormant period ─────────────────────────────────────────

#[test]
fn test_weight_decays_linearly_over_dormant_period() {
    let env = Env::default();
    let (pool, investor) = setup_decaying(&env);

    // Inside the grace window: full weight.
    env.ledger().set_sequence_number(100);
    assert_eq!(
        pool.client.get_vote_weight_multiplier_bps(&investor),
        10_000
    );
    assert_eq!(pool.client.get_governance_vote_weight(&investor), POSITION);

    // Halfway through decay: 10_000 - (8_000 * 500 / 1_000) = 6_000 bps.
    env.ledger().set_sequence_number(600);
    assert_eq!(pool.client.get_vote_weight_multiplier_bps(&investor), 6_000);
    assert_eq!(
        pool.client.get_governance_vote_weight(&investor),
        POSITION * 6 / 10
    );

    // Decay complete: pinned at the floor.
    env.ledger().set_sequence_number(1_100);
    assert_eq!(pool.client.get_vote_weight_multiplier_bps(&investor), 2_000);

    // Long past the end of decay: still at the floor, never below it.
    env.ledger().set_sequence_number(50_000);
    assert_eq!(pool.client.get_vote_weight_multiplier_bps(&investor), 2_000);
    assert_eq!(
        pool.client.get_governance_vote_weight(&investor),
        POSITION / 5
    );
}

#[test]
fn test_investor_without_position_has_no_vote_weight() {
    let env = Env::default();
    let (pool, _) = setup_decaying(&env);
    let stranger = funded(&env, &pool, POSITION);
    assert_eq!(pool.client.get_governance_vote_weight(&stranger), 0);
}

// ── Reset on qualifying activity ────────────────────────────────────────

#[test]
fn test_deposit_resets_weight_to_full() {
    let env = Env::default();
    let (pool, investor) = setup_decaying(&env);
    env.ledger().set_sequence_number(5_000);
    assert_eq!(pool.client.get_vote_weight_multiplier_bps(&investor), 2_000);

    pool.client
        .deposit(&investor, &(10 * UNIT), &Tranche::Senior);
    assert_eq!(
        pool.client.get_vote_weight_multiplier_bps(&investor),
        10_000
    );
    assert_eq!(
        pool.client.get_governance_vote_weight(&investor),
        POSITION + 10 * UNIT
    );
}

#[test]
fn test_withdrawal_resets_weight_to_full() {
    let env = Env::default();
    let (pool, investor) = setup_decaying(&env);
    env.ledger().set_sequence_number(5_000);
    assert_eq!(pool.client.get_vote_weight_multiplier_bps(&investor), 2_000);

    pool.client.withdraw(&investor, &(100 * UNIT));
    assert_eq!(
        pool.client.get_vote_weight_multiplier_bps(&investor),
        10_000
    );
    let remaining = pool.client.get_investor_info(&investor).deposited;
    assert_eq!(pool.client.get_governance_vote_weight(&investor), remaining);
}

#[test]
fn test_claim_resets_weight_to_full() {
    let env = Env::default();
    let (pool, investor) = setup_decaying(&env);
    let payer = funded(&env, &pool, 100 * UNIT);
    pool.client.deposit_fees(&payer, &(100 * UNIT));

    env.ledger().set_sequence_number(5_000);
    assert_eq!(pool.client.get_vote_weight_multiplier_bps(&investor), 2_000);

    assert!(pool.client.claim_yield(&investor) > 0);
    assert_eq!(
        pool.client.get_vote_weight_multiplier_bps(&investor),
        10_000
    );
    assert_eq!(pool.client.get_governance_vote_weight(&investor), POSITION);
}

// ── Economic claim is unaffected ────────────────────────────────────────

#[test]
fn test_decay_never_touches_economic_claim() {
    let env = Env::default();
    let pool = setup(&env);
    pool.client.set_vote_weight_decay(&0u32, &100u32, &0u32);

    // Two identical positions; only one goes dormant under decay.
    let dormant = funded(&env, &pool, POSITION);
    let active = funded(&env, &pool, POSITION);
    pool.client.deposit(&dormant, &POSITION, &Tranche::Senior);
    pool.client.deposit(&active, &POSITION, &Tranche::Senior);
    let payer = funded(&env, &pool, 100 * UNIT);
    pool.client.deposit_fees(&payer, &(100 * UNIT));

    let before = pool.client.get_investor_info(&dormant);
    let pending_before = pool.client.get_pending_yield(&dormant);

    env.ledger().set_sequence_number(10_000);
    assert_eq!(pool.client.get_vote_weight_multiplier_bps(&dormant), 0);
    assert_eq!(pool.client.get_governance_vote_weight(&dormant), 0);

    // Recorded principal and pending yield are exactly as before decay.
    assert_eq!(pool.client.get_investor_info(&dormant), before);
    assert_eq!(pool.client.get_pending_yield(&dormant), pending_before);
    assert_eq!(
        pool.client.get_pending_yield(&dormant),
        pool.client.get_pending_yield(&active)
    );

    // The fully decayed position still claims its full yield and
    // withdraws its full principal.
    let token = soroban_sdk::token::Client::new(&env, &pool.token);
    let balance_before = token.balance(&dormant);
    let claimed = pool.client.claim_yield(&dormant);
    assert_eq!(claimed, pending_before);
    pool.client.withdraw(&dormant, &POSITION);
    assert!(token.balance(&dormant) - balance_before >= claimed);
    assert_eq!(pool.client.get_investor_info(&dormant).deposited, 0);
}
