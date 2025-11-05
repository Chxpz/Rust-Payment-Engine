# Payments Engine (Rust)

A payments processor that reads a CSV of transactions, updates client accounts, and prints the final balances as CSV.

## Quick start

```bash
cargo test
```

This runs all tests: unit, integration, golden I/O, and strict/non‑strict parsing checks.

### What it does

* Builds and runs tests for deposits, withdrawals, disputes, resolves, and chargebacks.
* Runs the CLI on `examples/sample_input.csv` and compares the output.
* Checks both lenient and strict parsing modes.

## Behavior

* Uses `rust_decimal::Decimal` at 4 decimal places. Inputs with more than four fractional digits or negatives are invalid.
* Disputes apply only to **deposits**. Anything else is ignored.
* Disputing a deposit moves funds from `available` → `held`. `available` can go negative; `total` stays the same.
* Withdrawals do not overdraft. If funds are insufficient, the operation is ignored.
* Chargeback removes funds and locks the account.
* CSV parsing is streaming. Memory usage scales with the number of clients and deposits under dispute.


## Tests

```bash
cargo test            # unit + integration + property
cargo bench --quiet   # benchmark the CLI
```

## Design notes

* **Disputes only on deposits:** aligns with how real chargebacks work.
* **Duplicate tx ids:** duplicate deposits are ignored. Withdrawals aren’t indexed; repeating one replays it.
* **Negative available:** allowed to keep `total = available + held`.
* **Output order:** not defined, left unsorted.


## Disclaimer

Some parts of the code and README were refined with AI assistance to keep the project clean, consistent, and closely aligned with the original spec.
