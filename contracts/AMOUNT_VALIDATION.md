# Contract amount validation audit

Transaction amounts are validated through the shared, dependency-free
`contracts/amount_validation.rs` helpers. A transaction amount must be positive;
zero and negative values return the contract's existing `InvalidAmount` error
before any transfer, accounting write, or successful transaction event.

The lending pool's configured minimum deposit is also applied by the shared
minimum helper to `deposit`, `deposit_with_cap`, and `deposit_with_lockup`.
Amounts below a positive configured floor return `DepositBelowMinimum`; the
exact floor is accepted. A floor of zero disables the dust check, but never
allows a zero-value deposit.

## Audited public functions

### Lending pool: transaction amounts

The following public entrypoints reject zero with `PoolError::InvalidAmount`:

| Function | Amount input |
|---|---|
| `deposit` | `amount` |
| `deposit_with_cap` | `amount` |
| `deposit_with_lockup` | `amount` |
| `deposit_fees` | `amount` |
| `request_loan` | `principal` |
| `request_loan_with_term` | `principal` |
| `request_loan_with_origin` | `principal` |
| `request_loan_with_note` | `principal` |
| `disburse` | `amount` |
| `batch_disburse` | every `BatchDisburseItem.amount`; a zero item rejects the batch before events or transfers |
| `refund_milestone_dispute` | `amount` |
| `repay` | `amount` |
| `repay_batch` | every `BatchRepayItem.amount` (`BatchRepayError::InvalidAmount`) |
| `repay_with_asset` | `asset_amount`, and its converted pool-unit amount |
| `pay_principal` | `amount` |
| `payoff_with_quote` | `amount` |
| `set_loan_collateral` | `initial_collateral` |
| `top_up_collateral` | `amount` |
| `recover_default` | `recovered_amount` |
| `transfer_debt_shares` | `amount` |
| `withdraw` | `amount` |
| `inject_emergency_liquidity` | `amount` |
| `open_credit_line` | `approved_limit` |
| `draw_credit` | `amount` |
| `repay_credit` | `amount` |
| `preview_withdrawal_fee` | `amount` (read-only; returns `InvalidAmount` for a non-positive hypothetical amount) |
| `preview_withdrawal_fee_for` | `amount` (read-only; returns `InvalidAmount` for a non-positive hypothetical amount) |

`PoolError::InvalidAmount` is also used for negative transaction amounts. The
batch repayment API retains its public `BatchRepayError` wrapper and reports
the corresponding `BatchRepayError::InvalidAmount`.

### Escrow: transaction amounts

`deposit`, `top_up`, `transfer_between_goals`, and `configure_auto_deposit`
reject zero and negative transaction amounts with `EscrowError::InvalidAmount`.
Their guards execute before token transfers or accounting and success events.

### Governance and configuration values

Governance has no public transaction entrypoint that accepts a token amount.
`set_min_stake_to_submit` accepts a zero minimum to disable the stake gate;
negative values continue to be rejected. This is a configuration threshold,
not a zero-value transfer.

Likewise, zero remains meaningful for existing opt-out configuration values:

| Public function | Zero behavior |
|---|---|
| Lending pool `set_tranche_deposit_cap`, `set_investor_deposit_cap` | Removes the corresponding cap |
| Lending pool `set_daily_borrow_limit` | Disables the limit (`limit <= 0` remains supported) |
| Lending pool `set_keeper_reward` | Disables the reward when its cap is zero |
| Lending pool `set_late_fee_cap` | Disables the absolute cap limb |
| Lending pool `set_daily_repayment_cap` | Disables the daily cap |
| Lending pool `set_min_deposit_amount` | Disables the deposit floor |
| Lending pool `set_borrower_exposure_cap` | Disables the absolute exposure cap |
| Lending pool `set_max_single_withdrawal` | Disables the withdrawal cap |
| Escrow `set_hardship_config` | Disables the hardship cap |
| Governance `set_min_stake_to_submit` | Disables the minimum-stake gate |

These configuration values are checked for negatives where their existing
contracts require it; zero is intentionally not converted into a rejected
transaction because doing so would remove documented disable/reset behavior.
Read-only getters and amount-like values embedded in initialization/config
structs are not transaction amount entrypoints.
