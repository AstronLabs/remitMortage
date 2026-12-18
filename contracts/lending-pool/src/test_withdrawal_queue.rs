// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

//! FIFO withdrawal exit queue (issue #1073): immediate withdrawal when
//! liquidity is sufficient, queuing when it is not, in-order servicing as
//! liquidity arrives, and cancellation of a queued request.

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup};
use soroban_sdk::{testutils::Address as _, BytesN, Env};

#[test]
fn immediate_withdrawal_when_liquidity_is_sufficient() {
    let env = Env::default();
    let pool = setup(&env);
    let investor = funded(&env, &pool, 100_000_0000000i128);

    pool.client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);

    // Nothing else has drawn on the pool, so liquidity is plainly sufficient.
    let served_immediately = pool.client.request_withdrawal(&investor, &10_000_0000000i128);
    assert!(served_immediately);
    assert_eq!(pool.client.get_withdrawal_queue_len(), 0);
}

#[test]
fn queues_only_when_liquidity_is_genuinely_insufficient() {
    let env = Env::default();
    let pool = setup(&env);
    let investor = funded(&env, &pool, 100_000_0000000i128);
    let borrower = Address::generate(&env);
    let loan_id = BytesN::from_array(&env, &[71u8; 32]);

    pool.client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
    pool.client.request_loan(&borrower, &loan_id, &95_000_0000000i128);
    pool.client.approve_loan(&loan_id);
    // Available liquidity is now 100_000 - 95_000 = 5_000, far below the
    // withdrawal requested below.

    let served_immediately = pool.client.request_withdrawal(&investor, &20_000_0000000i128);
    assert!(!served_immediately);
    assert_eq!(pool.client.get_withdrawal_queue_len(), 1);
    assert_eq!(pool.client.get_withdrawal_queue_position(&investor), Some(0));
}

#[test]
fn queued_withdrawal_is_served_once_liquidity_arrives() {
    let env = Env::default();
    let pool = setup(&env);
    let investor = funded(&env, &pool, 100_000_0000000i128);
    let second_investor = funded(&env, &pool, 60_000_0000000i128);
    let borrower = Address::generate(&env);
    let loan_id = BytesN::from_array(&env, &[72u8; 32]);

    pool.client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
    pool.client.request_loan(&borrower, &loan_id, &95_000_0000000i128);
    pool.client.approve_loan(&loan_id);

    pool.client.request_withdrawal(&investor, &20_000_0000000i128);
    assert_eq!(pool.client.get_withdrawal_queue_len(), 1);

    // Can't claim yet: liquidity still doesn't cover the queued amount.
    let res = pool.client.try_claim_queued_withdrawal(&investor);
    assert_eq!(
        res.err().unwrap().unwrap(),
        WithdrawalQueueError::InsufficientLiquidity
    );

    // A fresh deposit brings liquidity above the queued amount.
    pool.client.deposit(&second_investor, &60_000_0000000i128, &Tranche::Senior);

    pool.client.claim_queued_withdrawal(&investor);
    assert_eq!(pool.client.get_withdrawal_queue_len(), 0);
}

#[test]
fn second_requester_cannot_jump_ahead_of_an_earlier_still_queued_request() {
    let env = Env::default();
    let pool = setup(&env);
    let investor_a = funded(&env, &pool, 100_000_0000000i128);
    let investor_b = funded(&env, &pool, 1_000_0000000i128);
    let borrower = Address::generate(&env);
    let loan_id = BytesN::from_array(&env, &[73u8; 32]);

    pool.client.deposit(&investor_a, &100_000_0000000i128, &Tranche::Senior);
    pool.client.deposit(&investor_b, &1_000_0000000i128, &Tranche::Senior);
    pool.client.request_loan(&borrower, &loan_id, &95_000_0000000i128);
    pool.client.approve_loan(&loan_id);
    // Available liquidity: 101_000 - 95_000 = 6_000.

    // Investor A queues for an amount liquidity can't cover.
    let a_served = pool.client.request_withdrawal(&investor_a, &20_000_0000000i128);
    assert!(!a_served);

    // Investor B's own, much smaller request would fit in current
    // liquidity, but A is already waiting, so B must queue behind them too.
    let b_served = pool.client.request_withdrawal(&investor_b, &500_0000000i128);
    assert!(!b_served);
    assert_eq!(pool.client.get_withdrawal_queue_position(&investor_a), Some(0));
    assert_eq!(pool.client.get_withdrawal_queue_position(&investor_b), Some(1));

    // B cannot claim out of turn even though liquidity covers B's amount.
    let res = pool.client.try_claim_queued_withdrawal(&investor_b);
    assert_eq!(
        res.err().unwrap().unwrap(),
        WithdrawalQueueError::NotAtFrontOfQueue
    );
}

#[test]
fn investor_can_cancel_their_own_queued_request() {
    let env = Env::default();
    let pool = setup(&env);
    let investor = funded(&env, &pool, 100_000_0000000i128);
    let borrower = Address::generate(&env);
    let loan_id = BytesN::from_array(&env, &[74u8; 32]);

    pool.client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
    pool.client.request_loan(&borrower, &loan_id, &95_000_0000000i128);
    pool.client.approve_loan(&loan_id);

    pool.client.request_withdrawal(&investor, &20_000_0000000i128);
    assert_eq!(pool.client.get_withdrawal_queue_len(), 1);

    pool.client.cancel_withdrawal_request(&investor);
    assert_eq!(pool.client.get_withdrawal_queue_len(), 0);
    assert_eq!(pool.client.get_withdrawal_queue_position(&investor), None);

    // Cancelling twice fails: there is nothing left to cancel.
    let res = pool.client.try_cancel_withdrawal_request(&investor);
    assert_eq!(res.err().unwrap().unwrap(), WithdrawalQueueError::NotQueued);
}

#[test]
fn cancelling_a_queued_request_restores_the_position_exactly() {
    let env = Env::default();
    let pool = setup(&env);
    let investor = funded(&env, &pool, 100_000_0000000i128);
    let borrower = Address::generate(&env);
    let loan_id = BytesN::from_array(&env, &[75u8; 32]);

    pool.client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
    pool.client.request_loan(&borrower, &loan_id, &95_000_0000000i128);
    pool.client.approve_loan(&loan_id);

    let before = pool.client.get_investor_info(&investor);
    let withdrawable_before = pool.client.get_withdrawable_amount(&investor);

    pool.client.request_withdrawal(&investor, &20_000_0000000i128);
    pool.client.cancel_withdrawal_request(&investor);

    // Exactly as if the request had never been made.
    assert_eq!(pool.client.get_investor_info(&investor), before);
    assert_eq!(pool.client.get_withdrawable_amount(&investor), withdrawable_before);
    assert_eq!(pool.client.get_withdrawal_queue_len(), 0);

    // And the investor can queue again, since the old request is gone.
    assert!(!pool.client.request_withdrawal(&investor, &20_000_0000000i128));
    assert_eq!(pool.client.get_withdrawal_queue_position(&investor), Some(0));
}

#[test]
fn investor_cannot_cancel_a_request_they_did_not_submit() {
    let env = Env::default();
    let pool = setup(&env);
    let investor_a = funded(&env, &pool, 60_000_0000000i128);
    let investor_b = funded(&env, &pool, 40_000_0000000i128);
    let borrower = Address::generate(&env);
    let loan_id = BytesN::from_array(&env, &[76u8; 32]);

    pool.client.deposit(&investor_a, &60_000_0000000i128, &Tranche::Senior);
    pool.client.deposit(&investor_b, &40_000_0000000i128, &Tranche::Senior);
    pool.client.request_loan(&borrower, &loan_id, &95_000_0000000i128);
    pool.client.approve_loan(&loan_id);

    pool.client.request_withdrawal(&investor_a, &20_000_0000000i128);
    assert_eq!(pool.client.get_withdrawal_queue_len(), 1);

    // B has no queued request, so B's cancel is rejected and A's is untouched.
    let res = pool.client.try_cancel_withdrawal_request(&investor_b);
    assert_eq!(res.err().unwrap().unwrap(), WithdrawalQueueError::NotQueued);
    assert_eq!(pool.client.get_withdrawal_queue_len(), 1);
    assert_eq!(pool.client.get_withdrawal_queue_position(&investor_a), Some(0));

    // Even with their own request queued, B's cancel only ever removes B's.
    pool.client.request_withdrawal(&investor_b, &10_000_0000000i128);
    pool.client.cancel_withdrawal_request(&investor_b);
    assert_eq!(pool.client.get_withdrawal_queue_len(), 1);
    assert_eq!(pool.client.get_withdrawal_queue_position(&investor_a), Some(0));
    assert_eq!(pool.client.get_withdrawal_queue_position(&investor_b), None);
}

#[test]
fn cancel_requires_the_investors_own_authorization() {
    let env = Env::default();
    let pool = setup(&env);
    let investor = funded(&env, &pool, 100_000_0000000i128);
    let borrower = Address::generate(&env);
    let loan_id = BytesN::from_array(&env, &[77u8; 32]);

    pool.client.deposit(&investor, &100_000_0000000i128, &Tranche::Senior);
    pool.client.request_loan(&borrower, &loan_id, &95_000_0000000i128);
    pool.client.approve_loan(&loan_id);
    pool.client.request_withdrawal(&investor, &20_000_0000000i128);

    pool.client.cancel_withdrawal_request(&investor);
    assert_eq!(
        env.auths().last().map(|(addr, _)| addr.clone()),
        Some(investor.clone())
    );
}
