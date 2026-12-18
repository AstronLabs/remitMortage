// Copyright (c) 2026 RemitMortgage Protocol Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]

use super::*;
use crate::test_support::{funded, setup};
use soroban_sdk::{
    testutils::{Address as _, Events as _},
    Address, BytesN, Symbol, Vec,
};

const UNIT: i128 = 1_0000000;

#[test]
fn zero_amounts_are_rejected_without_state_funds_or_success_events() {
    let env = Env::default();
    let pool = setup(&env);
    let investor = funded(&env, &pool, 20_000 * UNIT);
    let borrower = funded(&env, &pool, 20_000 * UNIT);
    pool.client
        .deposit(&investor, &(10_000 * UNIT), &Tranche::Senior);
    let loan_id = BytesN::from_array(&env, &[151; 32]);
    pool.client
        .request_loan(&borrower, &loan_id, &(1_000 * UNIT));
    pool.client.approve_loan(&loan_id);

    let token = token::Client::new(&env, &pool.token);
    let investor_balance = token.balance(&investor);
    let borrower_balance = token.balance(&borrower);
    let liquidity = pool.client.get_liquidity();
    let investor_record = pool.client.get_investor_info(&investor);
    let loan = pool.client.get_loan_info(&loan_id);
    let events = env.events().all().len();

    assert_eq!(
        pool.client
            .try_deposit_with_cap(&investor, &0, &Tranche::Senior, &None),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_deposit(&investor, &0, &Tranche::Senior),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client
            .try_deposit_with_lockup(&investor, &0, &Tranche::Senior, &LockupTier::None),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_deposit_fees(&borrower, &0),
        Err(Ok(PoolError::InvalidAmount))
    );

    for (index, request) in [
        pool.client
            .try_request_loan(&borrower, &BytesN::from_array(&env, &[1; 32]), &0),
        pool.client.try_request_loan_with_term(
            &borrower,
            &BytesN::from_array(&env, &[2; 32]),
            &0,
            &12,
        ),
        pool.client.try_request_loan_with_origin(
            &borrower,
            &BytesN::from_array(&env, &[3; 32]),
            &0,
            &Address::generate(&env),
        ),
        pool.client.try_request_loan_with_note(
            &borrower,
            &BytesN::from_array(&env, &[4; 32]),
            &0,
            &None,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            request,
            Err(Ok(PoolError::InvalidAmount)),
            "request {index}"
        );
    }

    assert_eq!(
        pool.client
            .try_disburse(&loan_id, &Address::generate(&env), &0),
        Err(Ok(PoolError::InvalidAmount))
    );
    let zero_disbursement = Vec::from_array(
        &env,
        [
            BatchDisburseItem {
                loan_id: loan_id.clone(),
                recipient: Address::generate(&env),
                amount: UNIT,
            },
            BatchDisburseItem {
                loan_id: loan_id.clone(),
                recipient: Address::generate(&env),
                amount: 0,
            },
        ],
    );
    assert_eq!(
        pool.client.try_batch_disburse(&zero_disbursement),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_refund_milestone_dispute(&loan_id, &0),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_repay(&borrower, &loan_id, &0),
        Err(Ok(PoolError::InvalidAmount))
    );
    let zero_repayment = Vec::from_array(
        &env,
        [
            BatchRepayItem {
                loan_id: loan_id.clone(),
                amount: UNIT,
            },
            BatchRepayItem {
                loan_id: loan_id.clone(),
                amount: 0,
            },
        ],
    );
    assert_eq!(
        pool.client.try_repay_batch(&borrower, &zero_repayment),
        Err(Ok(BatchRepayError::InvalidAmount))
    );
    assert_eq!(
        pool.client
            .try_repay_with_asset(&borrower, &loan_id, &Address::generate(&env), &0,),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_pay_principal(&borrower, &loan_id, &0),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_payoff_with_quote(&borrower, &loan_id, &0),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_set_loan_collateral(
            &loan_id,
            &0,
            &3_000,
            &Symbol::new(&env, "real_estate"),
        ),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_top_up_collateral(&loan_id, &borrower, &0),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_recover_default(&loan_id, &0),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_transfer_debt_shares(
            &investor,
            &Address::generate(&env),
            &Tranche::Senior,
            &0,
        ),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_withdraw(&investor, &0),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_preview_withdrawal_fee(&0),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_preview_withdrawal_fee_for(&investor, &0),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_inject_emergency_liquidity(&1, &0),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_open_credit_line(&borrower, &0, &500),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_draw_credit(&borrower, &0),
        Err(Ok(PoolError::InvalidAmount))
    );
    assert_eq!(
        pool.client.try_repay_credit(&borrower, &0),
        Err(Ok(PoolError::InvalidAmount))
    );

    assert_eq!(env.events().all().len(), events);
    assert_eq!(token.balance(&investor), investor_balance);
    assert_eq!(token.balance(&borrower), borrower_balance);
    assert_eq!(pool.client.get_liquidity(), liquidity);
    assert_eq!(pool.client.get_investor_info(&investor), investor_record);
    assert_eq!(pool.client.get_loan_info(&loan_id), loan);
    assert_eq!(pool.client.get_credit_line(&borrower), None);
}

#[test]
fn shared_deposit_floor_applies_at_and_below_boundary_to_all_deposit_entrypoints() {
    let env = Env::default();
    let pool = setup(&env);
    let investor = funded(&env, &pool, 10 * UNIT);
    let minimum = 5 * UNIT;
    pool.client.set_min_deposit_amount(&minimum);
    let token = token::Client::new(&env, &pool.token);
    let investor_balance = token.balance(&investor);
    let liquidity = pool.client.get_liquidity();
    let events = env.events().all().len();

    assert_eq!(
        pool.client
            .try_deposit(&investor, &(minimum - 1), &Tranche::Senior),
        Err(Ok(PoolError::DepositBelowMinimum))
    );
    let capped_investor = funded(&env, &pool, 10 * UNIT);
    let capped_investor_balance = token.balance(&capped_investor);
    assert_eq!(
        pool.client
            .try_deposit_with_cap(&capped_investor, &(minimum - 1), &Tranche::Junior, &None,),
        Err(Ok(PoolError::DepositBelowMinimum))
    );
    assert_eq!(token.balance(&investor), investor_balance);
    assert_eq!(token.balance(&capped_investor), capped_investor_balance);
    assert_eq!(pool.client.get_liquidity(), liquidity);
    assert_eq!(env.events().all().len(), events);

    pool.client
        .deposit_with_cap(&capped_investor, &minimum, &Tranche::Junior, &None);
    pool.client.deposit(&investor, &minimum, &Tranche::Senior);

    let lockup_investor = funded(&env, &pool, 10 * UNIT);
    let lockup_investor_balance = token.balance(&lockup_investor);
    let before_lockup_attempt = env.events().all().len();
    assert_eq!(
        pool.client.try_deposit_with_lockup(
            &lockup_investor,
            &(minimum - 1),
            &Tranche::Senior,
            &LockupTier::None,
        ),
        Err(Ok(PoolError::DepositBelowMinimum))
    );
    assert_eq!(token.balance(&lockup_investor), lockup_investor_balance);
    assert_eq!(env.events().all().len(), before_lockup_attempt);
    assert_eq!(env.events().all().len(), events + 2);
    pool.client.deposit_with_lockup(
        &lockup_investor,
        &minimum,
        &Tranche::Senior,
        &LockupTier::None,
    );
    assert_eq!(pool.client.get_liquidity(), 3 * minimum);
    assert_eq!(env.events().all().len(), before_lockup_attempt + 1);
}
