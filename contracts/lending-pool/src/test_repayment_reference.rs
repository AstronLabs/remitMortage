// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup, Pool};
use soroban_sdk::{
    testutils::Events as _, token::Client as TokenClient, Address, BytesN, Env, Symbol, TryFromVal,
    Val, Vec,
};

const UNIT: i128 = 1_0000000;
const PRINCIPAL: i128 = 10_000 * UNIT;
const PAYMENT: i128 = 100 * UNIT;

fn pool_with_loan(env: &Env) -> (Pool<'_>, Address, BytesN<32>) {
    let pool = setup(env);
    let investor = funded(env, &pool, PRINCIPAL * 2);
    pool.client
        .deposit(&investor, &(PRINCIPAL * 2), &Tranche::Senior);

    let borrower = funded(env, &pool, PRINCIPAL);
    let loan_id = BytesN::from_array(env, &[101; 32]);
    pool.client.request_loan(&borrower, &loan_id, &PRINCIPAL);
    pool.client.approve_loan(&loan_id);
    pool.client.add_contractor(&borrower);
    pool.client.disburse(&loan_id, &borrower, &PRINCIPAL);
    (pool, borrower, loan_id)
}

fn last_repay_reference(env: &Env) -> Option<soroban_sdk::String> {
    let repay = Symbol::new(env, "repay");
    let events = env.events().all();
    for (_, topics, data) in events.iter().rev() {
        let is_repay_v2 = topics.len() == 2
            && Symbol::try_from_val(env, &topics.get(0).unwrap())
                .map(|symbol| symbol == repay)
                .unwrap_or(false)
            && u32::try_from_val(env, &topics.get(1).unwrap()).unwrap_or_default() == 2;
        if is_repay_v2 {
            let fields = Vec::<Val>::try_from_val(env, &data).unwrap();
            return Option::<soroban_sdk::String>::try_from_val(env, &fields.get(4).unwrap())
                .unwrap();
        }
    }
    panic!("repay v2 event not found");
}

#[test]
fn repayment_reference_is_included_unchanged_in_event() {
    let env = Env::default();
    let (pool, borrower, loan_id) = pool_with_loan(&env);
    let token = TokenClient::new(&env, &pool.token);
    let reference = soroban_sdk::String::from_str(&env, "batch-2026-11-29-é001");
    let borrower_balance = token.balance(&borrower);
    let pool_balance = token.balance(&pool.client.address);
    let repaid_before = pool.client.get_loan_info(&loan_id).repaid;

    pool.client
        .repay_with_reference(&borrower, &loan_id, &PAYMENT, &Some(reference.clone()));

    assert_eq!(last_repay_reference(&env), Some(reference));
    assert_eq!(
        pool.client.get_loan_info(&loan_id).repaid,
        repaid_before + PAYMENT
    );
    assert_eq!(token.balance(&borrower), borrower_balance - PAYMENT);
    assert_eq!(token.balance(&pool.client.address), pool_balance + PAYMENT);
}

#[test]
fn repayment_without_reference_remains_supported_and_emits_none() {
    let env = Env::default();
    let (pool, borrower, loan_id) = pool_with_loan(&env);

    pool.client.repay(&borrower, &loan_id, &PAYMENT);

    assert_eq!(last_repay_reference(&env), None);
    assert_eq!(
        pool.client.get_loan_info(&loan_id).repaid,
        PAYMENT,
        "the original repayment entrypoint keeps working"
    );
}

#[test]
fn repayment_reference_at_maximum_length_is_accepted() {
    let env = Env::default();
    let (pool, borrower, loan_id) = pool_with_loan(&env);
    let reference = "r".repeat(MAX_REPAYMENT_REFERENCE_BYTES as usize);
    let reference = soroban_sdk::String::from_str(&env, &reference);

    pool.client
        .repay_with_reference(&borrower, &loan_id, &PAYMENT, &Some(reference.clone()));

    assert_eq!(reference.len(), MAX_REPAYMENT_REFERENCE_BYTES);
    assert_eq!(last_repay_reference(&env), Some(reference));
}

#[test]
fn overlength_reference_is_rejected_without_state_or_funds_changed() {
    let env = Env::default();
    let (pool, borrower, loan_id) = pool_with_loan(&env);
    let token = TokenClient::new(&env, &pool.token);
    let reference = "r".repeat(MAX_REPAYMENT_REFERENCE_BYTES as usize + 1);
    let reference = soroban_sdk::String::from_str(&env, &reference);
    let loan_before = pool.client.get_loan_info(&loan_id);
    let schedule_before = pool.client.get_repayment_schedule(&loan_id);
    let borrower_balance_before = token.balance(&borrower);
    let pool_balance_before = token.balance(&pool.client.address);
    let liquidity_before = pool.client.get_liquidity();
    let events_before = env.events().all().len();

    let result =
        pool.client
            .try_repay_with_reference(&borrower, &loan_id, &PAYMENT, &Some(reference));

    assert_eq!(result.err().unwrap().unwrap(), PoolError::InvalidAmount);
    assert_eq!(pool.client.get_loan_info(&loan_id), loan_before);
    assert_eq!(
        pool.client.get_repayment_schedule(&loan_id),
        schedule_before
    );
    assert_eq!(token.balance(&borrower), borrower_balance_before);
    assert_eq!(token.balance(&pool.client.address), pool_balance_before);
    assert_eq!(pool.client.get_liquidity(), liquidity_before);
    assert_eq!(env.events().all().len(), events_before);
}
