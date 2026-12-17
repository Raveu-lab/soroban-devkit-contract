# Glossary — soroban-devkit-contracts

Short explanations of Soroban terms a newcomer meets while working in this
repo, written against how the network actually behaves rather than by
analogy. Each entry names the places in this repository where the concept
shows up, so the glossary doubles as an index into the contracts.

---

## `Error(Contract, #N)` — on-chain contract error codes

When a call to one of this repo's contracts fails its own explicit guard,
the failure surfaces on-chain (and in `stellar` CLI output) as something
like `Error(Contract, #3)`. That string is the display form of a Soroban
`Error` value whose type is `ScErrorType::Contract` and whose `u32` code is
the number after the `#`. The number is not a line number, a panic index,
or a network-wide registry — it is the discriminant of one variant of the
called contract's own error enum.

How the number gets there, end to end:

1. Each contract defines its error enum with the SDK's `#[contracterror]`
   attribute (for example `EscrowError` in
   [`contracts/escrow/src/errors.rs`](contracts/escrow/src/errors.rs)). The
   enum is `#[repr(u32)]` and every variant carries an explicit
   discriminant, e.g. `NotActive = 2`. The macro also emits the enum into
   the contract's spec, so bindings generated from the wasm can decode the
   code back into the variant name.
2. At runtime the contract raises the error in one of two ways: by
   returning `Err(variant)` from a `Result`-returning function, or by
   calling `panic_with_error!(&env, variant)`. Both convert the variant to
   the same host value — an `Error` whose type is `Contract` and whose code
   is the variant's `u32` discriminant. This repo's contracts use the
   `panic_with_error!` form throughout their guards.
3. The invocation traps with that error instead of completing, the
   transaction fails, and every layer above (host, RPC, CLI, bindings)
   renders it as `Error(Contract, #N)` with `N` the discriminant.

So to turn `Error(Contract, #3)` back into a human-readable reason: find
the contract you called (its ID is in [`ADDRESSES.md`](ADDRESSES.md)),
open that contract's `src/errors.rs`, and read the variant whose
discriminant is `3`. The equivalent modules are:

- [`contracts/token/src/errors.rs`](contracts/token/src/errors.rs)
- [`contracts/access-control/src/errors.rs`](contracts/access-control/src/errors.rs)
- [`contracts/upgradeable/src/errors.rs`](contracts/upgradeable/src/errors.rs)
- [`contracts/multisig/src/errors.rs`](contracts/multisig/src/errors.rs)
- [`contracts/escrow/src/errors.rs`](contracts/escrow/src/errors.rs)
- [`contracts/vesting/src/errors.rs`](contracts/vesting/src/errors.rs)
- [`contracts/oracle/src/errors.rs`](contracts/oracle/src/errors.rs)
- [`contracts/dao-voting/src/errors.rs`](contracts/dao-voting/src/errors.rs)

Two properties follow from the mechanism and are worth internalizing:

- **Discriminants are a public interface.** They are compiled into the
  deployed wasm and consumed by clients, so they must never be reordered
  or reused; new variants get new numbers. Every `errors.rs` in this repo
  states this rule in its module doc.
- **A raw `panic!("...")` does not produce one of these.** A plain Rust
  panic raises an internal-error trap instead of a typed contract error,
  and surfaces as an opaque failure such as `VM call trapped:
  UnreachableCodeReached` with no code to look up. That difference is why
  this repo converted every guard to `panic_with_error!` (see
  [CHANGELOG.md](CHANGELOG.md)) — a typed error can be matched on, a raw
  trap string cannot.

Codes from *other* error types exist in the same display family, e.g.
`Error(Network, #N)` for host/network-level failures; the word inside the
parentheses is the `ScErrorType`, and only the `Contract` type carries a
contract-defined enum behind it.

---

## Storage TTL, rent, and the persistent/temporary/instance trade-off

Soroban has no free, forever storage. Contract state lives in ledger
entries, and every entry carries a TTL — a number of *ledgers*, not
seconds — after which it stops being live. Choosing a storage type for a
new feature is mostly choosing what expiry should do and what staying alive
should cost:

- **Instance storage** (`env.storage().instance()`) is a single ledger
  entry shared by the whole contract. Everything in it is loaded on every
  invocation, it must all fit in the per-entry size cap together, and its
  TTL covers the contract's code entry too, so an expired instance makes
  the entire contract uncallable. On expiry it is *archived*: still on
  ledger, but requiring a restore before any invocation can touch it.
- **Persistent storage** (`env.storage().persistent()`) is one independent
  ledger entry per key, for state that must survive indefinitely —
  balances, escrows, schedules, role assignments. On expiry it is also
  *archived*, not deleted; restoring it later charges rent and resource
  fees again.
- **Temporary storage** (`env.storage().temporary()`) rents at roughly half
  the rate of persistent entries and, crucially, expiry *deletes* the
  entry permanently — no archive, no restore. It also has a network
  minimum TTL on creation of about a day of ledgers, so it cannot be used
  as a shorter-lived scratch cell. It fits data whose loss is acceptable
  or whose validity provably ends at a known ledger.

The costs that drive the trade-off:

- **Rent is charged when an entry is created or grows, and when its TTL is
  extended** — keeping an entry alive longer costs proportionally more,
  keyed to entry size and ledgers added. Nothing extends a TTL by itself:
  the host never bumps a TTL merely because an entry was read, so every
  extension is an explicit `extend_ttl(threshold, extend_to)` call (a
  no-op while at least `threshold` ledgers remain) or an off-chain
  `ExtendFootprintTTLOp`. The recurring-style pattern in this repo's
  contracts — bumping an entry's TTL toward `env.storage().max_ttl()` on
  every write and successful read — is that explicit policy, not something
  the network does for you.
- **Expiry is not a security boundary.** Anyone can extend anyone's entry
  TTL with an `ExtendFootprintTTLOp`; there is no access control on it. A
  deadline the contract must enforce belongs inside the value (this repo's
  token stores each allowance's `expiration_ledger` in its value and
  checks it on read, rather than trusting the storage TTL to expire it).
- **Temporary deletes, persistent/instance archives.** That is the whole
  cost asymmetry between the two types with TTLs worth managing: paying
  persistent rent buys recoverability, paying temporary rent buys deletion.

Where this shows up in the repo: every persistent-storage contract runs
its TTL extension through helpers in its `src/storage.rs` (for example
`extend_escrow_ttl` in
[`contracts/escrow/src/storage.rs`](contracts/escrow/src/storage.rs) and
its counterparts in the other contracts), and each contract that uses
instance storage also extends the instance TTL on its `Count`/`Admin`
accessors. The per-contract notes in
[ARCHITECTURE.md](ARCHITECTURE.md) record which entries each contract
keeps in which type. Tests asserting the bump-on-write and bump-on-read
behavior live alongside each contract's other tests in its `src/lib.rs`.

---

See [docs/DEPLOYING.md](docs/DEPLOYING.md) for verifying that a deployed
contract's wasm hash matches this repository's source at a given commit.
