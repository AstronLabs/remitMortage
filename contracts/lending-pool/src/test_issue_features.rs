#![cfg(test)]

use super::test_support::{funded, setup};
use super::*;
use soroban_sdk::{testutils::{Address as _, Ledger as _}, Env};

#[test]
fn large_deposit_sets_informational_flag_and_still_deposits() {
    let env = Env::default();
    let pool = setup(&env);
    let investor = funded(&env, &pool, 60_000);
    pool.client.set_reverify_threshold(&50_000);
    pool.client.deposit(&investor, &40_000, &Tranche::Senior);
    assert_eq!(pool.client.get_investor_verification_status(&investor), (40_000, false));
    pool.client.deposit(&investor, &20_000, &Tranche::Senior);
    assert_eq!(pool.client.get_investor_verification_status(&investor), (60_000, true));
    assert_eq!(pool.client.get_investor_info(&investor).deposited, 60_000);

    let large_investor = funded(&env, &pool, 60_000);
    pool.client.deposit(&large_investor, &60_000, &Tranche::Senior);
    assert_eq!(pool.client.get_investor_verification_status(&large_investor), (60_000, true));
}

#[test]
fn reporting_periods_snapshot_immutably_and_close_sequentially() {
    let env = Env::default();
    let pool = setup(&env);
    let investor = funded(&env, &pool, 110_000);
    pool.client.deposit(&investor, &100_000, &Tranche::Senior);
    pool.client.close_reporting_period(&1);
    let first = pool.client.get_reporting_snapshot(&1).unwrap();
    assert_eq!(first.total_deposits, 100_000);
    assert!(pool.client.try_close_reporting_period(&3).is_err());
    pool.client.deposit(&investor, &10_000, &Tranche::Senior);
    assert_eq!(pool.client.get_reporting_snapshot(&1).unwrap(), first);
    pool.client.close_reporting_period(&2);
    assert_eq!(pool.client.get_reporting_snapshot(&2).unwrap().total_deposits, 110_000);
}

#[test]
fn large_prepayment_requires_elapsed_notice_but_small_payment_does_not() {
    let env = Env::default();
    let pool = setup(&env);
    let investor = funded(&env, &pool, 1_000);
    let borrower = funded(&env, &pool, 1_100);
    let contractor = Address::generate(&env);
    let loan_id = BytesN::from_array(&env, &[8u8; 32]);
    pool.client.deposit(&investor, &1_000, &Tranche::Senior);
    pool.client.request_loan(&borrower, &loan_id, &1_000);
    pool.client.approve_loan(&loan_id);
    pool.client.add_contractor(&contractor);
    pool.client.disburse(&loan_id, &contractor, &1_000);
    pool.client.set_prepayment_notice_config(&5_000, &10);
    pool.client.repay(&borrower, &loan_id, &400);
    assert!(pool.client.try_repay(&borrower, &loan_id, &600).is_err());
    pool.client.notify_prepayment(&borrower, &loan_id);
    env.ledger().set_sequence_number(env.ledger().sequence() + 10);
    pool.client.repay(&borrower, &loan_id, &600);
}
