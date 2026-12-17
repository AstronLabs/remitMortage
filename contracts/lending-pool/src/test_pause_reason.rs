// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

use super::*;
use crate::pause_reason::PauseReason;
use crate::test_support::setup;
use soroban_sdk::Env;

#[test]
fn pause_without_a_recognized_reason_is_rejected() {
    let env = Env::default();
    let pool = setup(&env);

    assert_eq!(
        pool.client.try_pause_with_reason(&99u32),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert!(!pool.client.is_paused());
}

#[test]
fn reason_is_readable_after_unpausing() {
    let env = Env::default();
    let pool = setup(&env);

    pool.client.pause_with_reason(&(PauseReason::OracleFailure as u32));
    assert!(pool.client.is_paused());
    assert_eq!(pool.client.get_last_pause_reason(), Some(PauseReason::OracleFailure));

    pool.client.unpause();
    assert!(!pool.client.is_paused());
    assert_eq!(pool.client.get_last_pause_reason(), Some(PauseReason::OracleFailure));
}

#[test]
fn a_valid_reason_still_pauses_the_pool() {
    let env = Env::default();
    let pool = setup(&env);

    pool.client.pause_with_reason(&(PauseReason::PlannedMaintenance as u32));
    assert!(pool.client.is_paused());
}
