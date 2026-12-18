// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

use super::*;
use crate::test_support::setup;
use soroban_sdk::Env;

#[test]
fn collected_application_fee_rounds_up_on_a_remainder() {
    let env = Env::default();
    let pool = setup(&env);
    let mut config = env.as_contract(&pool.client.address, || {
        LendingPoolContract::read_config(&env).unwrap()
    });
    config.application_fee_bps = 1;

    assert_eq!(
        LendingPoolContract::calculate_application_fee(&config, 10_001),
        Ok(2)
    );
    assert_eq!(LendingPoolContract::calculate_extension_fee(10_001, 1), 2);
}

#[test]
fn pool_payout_fees_round_down_on_a_remainder() {
    let env = Env::default();
    let pool = setup(&env);
    let mut config = env.as_contract(&pool.client.address, || {
        LendingPoolContract::read_config(&env).unwrap()
    });

    config.origination_fee_bps = 1;
    assert_eq!(
        LendingPoolContract::calculate_origination_fee(&config, 10_001),
        Ok((2, 9_999))
    );
    assert_eq!(LendingPoolContract::calculate_fee_amount(10_001, 1), 2);
    assert_eq!(premium_for(10_001), 6);

    config.fee_switch_bps = 1;
    assert_eq!(
        LendingPoolContract::split_protocol_fee(&config, 10_001),
        (2, 9_999)
    );
}
