# Governance contract

The governance wrapper manages signer proposals, voting, and optional proposer
stake thresholds. Its only public `i128` configuration input is
`set_min_stake_to_submit`; zero intentionally disables the stake gate, while
negative values remain invalid. Governance exposes no public token-transfer
entrypoint accepting an amount.

See the cross-contract public amount validation inventory in
[`../AMOUNT_VALIDATION.md`](../AMOUNT_VALIDATION.md).
