# Partial scheduled payments

The backend previews full installments in paymentPreview.ts. Settlement follows
the lending pool's repay implementation in contracts/lending-pool/src/lib.rs.

1. Accrue interest and validate the amount. Within the payment window, an
   installment shortfall is accepted without advancing the schedule. Once a
   late penalty applies, anything below the installment plus capped penalty
   fails in full. No partial fee is collected.
2. For ordinary amortizing loans, credit the entire accepted amount to repaid
   and reduce outstanding debt by that amount. Outstanding principal for
   principal-only prepayments is max(principal − repaid, 0). During an
   interest-only phase, only the excess over monthly interest retires principal.
3. For investor accounting, compute simple interest I as floor(principal ×
   rateBps / 10000). Attribute floor(I × payment / (principal + I)) to
   interest. The remainder represents principal recovery. Apply any reward
   halving, then take the protocol fee from effective interest, rounding up
   to a stroop. Distribute the remaining yield.

At 8% with no halving and a 1% fee, 1 stroop produces no interest or fee,
14 produces 1 stroop of interest consumed by the fee, and 2700 produces
200 interest and a 2-stroop fee. All three reduce debt by the full payment.
The regression test is partial_application in test_repay_batch.rs.
