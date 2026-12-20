# soroban-devkit-contracts

> Reference and example Soroban smart contracts for the Soroban DevKit ecosystem.

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![CI](https://github.com/Raveu-lab/soroban-devkit-contract/actions/workflows/ci.yml/badge.svg)](https://github.com/Raveu-lab/soroban-devkit-contract/actions)

**▶ [See the safety guards enforced on-chain](demo/)** — a walkthrough calling the live testnet deployments, with real captured output. No key or funded account needed.

---

## What is this?

`soroban-devkit-contracts` is the contracts repository for the Soroban DevKit. It serves two purposes:

1. **Reference contracts** — well-documented, production-quality Soroban contracts that demonstrate best practices for common patterns (tokens, access control, upgradeable contracts, multi-sig, etc.)
2. **Test fixtures** — the contracts used by `soroban-devkit-core` and `soroban-devkit-cli` for integration testing and live demos

Every contract in this repo is:
- Written in Rust using the Soroban SDK
- Built with `#![no_std]` so it does not depend on Rust's standard library, which is unavailable in Soroban's WebAssembly contract environment; contracts use the Soroban SDK's runtime APIs instead
- Fully tested with the Soroban test harness
- Annotated with inline documentation explaining every design decision
- Deployed to testnet with a known contract ID for use in examples

---

## Why it exists

Most Soroban examples in the wild are minimal stubs — just enough to demonstrate a single concept. When developers try to build something real, they hit a wall: how do you structure an upgradeable contract? How do you emit events correctly? How do you handle access control without a standard library?

This repo answers those questions with complete, readable, real-world contracts that you can use as a reference or fork as a starting point.

---

## Prerequisites

- Rust (stable) — install via [rustup](https://rustup.rs)
- Stellar CLI — `cargo install --locked stellar-cli` (the `soroban-cli` crate name still works too — both are published by the same Stellar team and install the same `stellar` binary — but `stellar-cli` is the name actually used elsewhere in this project, e.g. `stellar contract build`)
- Docker (for running a local Stellar node) — [docker.com](https://docker.com)

---

## Quick Start

Clone and build all contracts:

```bash
git clone https://github.com/Raveu-lab/soroban-devkit-contract
cd soroban-devkit-contract
cargo build --target wasm32v1-none --release
```

Run all tests:

```bash
cargo test
```

---

## Contracts

### `token`

A full SEP-41 fungible token contract. Implements the state-changing `transfer`, `approve`, `transfer_from`, `mint`, `burn`, `burn_from`, and `clawback` (each emitting a structured event), plus the read-only `balance`, `allowance`, `name`, `symbol`, and `decimals` views. One deliberate deviation: `approve`'s expiry parameter is named `expiry_ledger` where SEP-41 calls it `live_until_ledger`. The semantics match; the name appears in the contract spec, so renaming it would change the deployed interface. `clawback_enabled` is fixed at `initialize()` — like Stellar classic assets, it can't be turned on or off afterward.

```
contracts/token/
├── src/
│   ├── lib.rs        # Contract entry point and public interface
│   ├── storage.rs    # Ledger key definitions and TTL management
│   ├── events.rs     # Typed event emission helpers
│   ├── errors.rs     # ContractError enum
│   └── types.rs      # Shared data types
└── Cargo.toml
```

---

### `access-control`

A role-based access control contract that can be used as a dependency by other contracts. Supports multiple roles, role assignment, and role revocation.

```
contracts/access-control/
├── src/
│   ├── lib.rs
│   ├── storage.rs
│   ├── events.rs
│   └── errors.rs
└── Cargo.toml
```

---

### [`upgradeable`](contracts/upgradeable/README.md)

Demonstrates the correct pattern for deploying an upgradeable Soroban contract using WASM hash replacement. Includes a migration function and version tracking.

```
contracts/upgradeable/
├── src/
│   ├── lib.rs
│   ├── storage.rs
│   ├── events.rs
│   ├── errors.rs
│   └── migration.rs
└── Cargo.toml
```

---

### `multisig`

A multi-signature contract that holds funds and requires M-of-N signers to approve any transfer. A good reference for threshold authorization patterns.

```
contracts/multisig/
├── src/
│   ├── lib.rs
│   ├── storage.rs
│   ├── events.rs
│   ├── errors.rs
│   ├── types.rs
│   └── token_client.rs
└── Cargo.toml
```

---

### `event-rich`

A minimal contract designed specifically to emit a wide variety of event types and structures. This is the primary test fixture for `soroban-devkit-core`'s `EventDecoder` and `ContractMonitor`.

```
contracts/event-rich/
├── src/
│   └── lib.rs
└── Cargo.toml
```

---

### `escrow`

A time-locked escrow contract with dispute resolution. A depositor locks tokens for a recipient and names an arbiter. The depositor can release early at any time; once `release_time` passes, anyone can trigger the release. Either party can raise a dispute before then, after which only the arbiter may release or refund.

```
contracts/escrow/
├── src/
│   ├── lib.rs
│   ├── storage.rs
│   ├── events.rs
│   ├── errors.rs
│   ├── types.rs
│   └── token_client.rs
└── Cargo.toml
```

---

### `vesting`

Linear token vesting with a cliff. A depositor locks tokens for a beneficiary that vest linearly from `start_time` over `vesting_duration` seconds — nothing is claimable until `cliff_duration` passes, at which point whatever has accrued becomes claimable at once. The depositor can revoke at any time before full vesting: the beneficiary keeps whatever has vested, and the unvested remainder is refunded to the depositor.

```
contracts/vesting/
├── src/
│   ├── lib.rs
│   ├── storage.rs
│   ├── events.rs
│   ├── errors.rs
│   ├── types.rs
│   └── token_client.rs
└── Cargo.toml
```

---

### [`oracle`](contracts/oracle/README.md)

A simple price feed. The admin publishes a price per asset (identified by a `Symbol`, e.g. `XLM` or `BTC`); anyone can read the latest price and check whether it's older than a caller-supplied max age. The contract doesn't enforce staleness itself — "too old" depends entirely on what the reader is using the price for.

```
contracts/oracle/
├── src/
│   ├── lib.rs
│   ├── storage.rs
│   ├── events.rs
│   ├── errors.rs
│   └── types.rs
└── Cargo.toml
```

---

### `dao-voting`

On-chain proposal and voting, one-address-one-vote. Anyone can propose; any address can vote once per proposal, for or against, before its deadline. After the deadline, anyone can finalize it — simple majority, with a tie counting as rejected. The contract only records outcomes; it doesn't execute anything itself, so pairing it with `access-control` or `multisig` to actually gate an action on a result is left to the composing contract.

```
contracts/dao-voting/
├── src/
│   ├── lib.rs
│   ├── storage.rs
│   ├── events.rs
│   ├── errors.rs
│   └── types.rs
└── Cargo.toml
```

---



## Project Structure

```
soroban-devkit-contracts/
├── contracts/
│   ├── token/
│   ├── access-control/
│   ├── upgradeable/
│   ├── multisig/
│   ├── event-rich/
│   ├── escrow/
│   ├── vesting/
│   ├── oracle/
│   └── dao-voting/
├── deployments.json
├── Cargo.toml          # Workspace manifest
├── CONTRIBUTING.md
└── README.md
```

---

## Deployments

All 9 contracts are deployed to **Stellar testnet**. [`ADDRESSES.md`](ADDRESSES.md) is the single source of truth for contract IDs — it says so explicitly — and [`deployments.json`](deployments.json) is its machine-readable counterpart. Both are updated on every deploy/redeploy.

This section used to duplicate the address table directly. That table went stale twice (escrow/vesting after a 2026-10-11 redeploy, token/access-control after a 2026-10-22 redeploy) because only `ADDRESSES.md`/`deployments.json` were updated each time, exactly the "doc claims something that isn't true anymore" pattern this project watches for. Removed rather than re-synced, so there's only one place left to go stale.

---

This is the **best entry point for new contributors** — writing a Rust contract or adding tests to an existing one is one of the most accessible ways to contribute to the ecosystem.

See [CONTRIBUTING.md](CONTRIBUTING.md) for setup instructions and how to pick up an issue.

[GLOSSARY.md](GLOSSARY.md) explains the on-chain error-code and storage-TTL/rent concepts this repo's contracts and docs lean on, and [docs/DEPLOYING.md](docs/DEPLOYING.md) covers verifying a deployed contract's wasm hash against this source.

**Good first issues** are tagged [`good first issue`](https://github.com/Raveu-lab/soroban-devkit-contract/issues?q=label%3A%22good+first+issue%22) on GitHub.

---

## Roadmap

- [ ] Property-based fuzz tests for all contracts using `cargo-fuzz`
- [ ] Formal verification annotations using Komet

See [CHANGELOG.md](CHANGELOG.md) for what's actually shipped so far, and [ADDRESSES.md](ADDRESSES.md) for deployment history.

---
## FAQ

### Why use `panic_with_error!` with typed errors instead of `panic!` strings?

Soroban clients can identify a typed contract error by its numeric error code and map it to a documented error, making it more predictable to handle than a Wasm panic. A raw `panic!` string is not a reliable on-chain result for clients: they typically see a generic VM/Wasm failure rather than a stable contract error code. Local diagnostics may show more detail, but callers should not depend on the panic text.

Typed errors can also avoid the extra Wasm data and runtime work involved in carrying or formatting a message, which matters in a metered environment. This is not a guarantee that every typed error costs less gas: the difference depends on the code path, and failing calls still consume resources. Prefer typed errors for stable, machine-readable failure handling; use panic strings mainly for debugging.


## License

MIT — see [LICENSE](LICENSE).

Built for the Stellar ecosystem.
