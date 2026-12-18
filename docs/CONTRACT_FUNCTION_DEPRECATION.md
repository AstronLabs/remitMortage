# Contract Function Deprecation Policy

A public contract function that needs replacing is not removed outright. It first
goes through a **deprecation period** in which it keeps working exactly as before,
tells every caller that it is going away, and names what to use instead.

This is implemented for the lending pool in `contracts/lending-pool/src/deprecation.rs`.

## Lifecycle

1. **Deprecate.** The admin calls
   `deprecate_function(function, replacement, removal_ledger)`.
   - `function` and `replacement` are function names (symbols); they must differ.
   - `removal_ledger` is the ledger sequence from which the function may be removed.
   - The notice is readable with `get_deprecation(function)` and announced with a
     `fn_deprec_set` event.
2. **Deprecation period.** The function behaves exactly as it did before. Its
   arguments, results, errors, storage effects and other events are unchanged. The
   only difference is one extra `fn_deprecated` event on **every** call.
3. **Removal.** Once `removal_ledger` has passed, a later release may remove the
   function. Until then it must stay.

## Minimum notice period

`removal_ledger` must be at least **3,110,400 ledgers** (about 180 days at 5 seconds
per ledger) after the ledger the function is deprecated on. `deprecate_function`
rejects anything sooner. A notice can be extended later but never shortened, so a
published removal date can only move away.

A function is only removed in a release made after its `removal_ledger`, and the
release notes for that release must list it.

## Detecting continued use

Every call to a deprecated function emits:

| Topics | Data |
| --- | --- |
| `fn_deprecated`, `<function name>`, `<event version>` | `(replacement, removal_ledger)` |

Indexers and monitoring should alert on `fn_deprecated` and report the callers still
on the old function before its removal date.

## Marking a function as deprecatable

A function opts in by calling the hook as its first statement:

```rust
deprecation::notice(&env, "my_function");
```

The hook is one storage read and does nothing until the admin has marked the function.
It never changes the function's result. It is currently wired into `request_loan` and
`deposit`; add it to any other public function before it is deprecated, in a release
that is made before the notice is published.

## Example

```text
deprecate_function(request_loan, request_loan_with_term, <now + 3_110_400 or later>)
```

`request_loan` keeps creating loans, and each call emits
`fn_deprecated(request_loan) -> (request_loan_with_term, removal_ledger)`.
