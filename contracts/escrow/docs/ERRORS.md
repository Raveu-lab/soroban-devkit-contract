# EscrowError codes

Every explicit panic in the escrow contract goes through `panic_with_error!`,
so a failed invocation surfaces a matchable `Error(Contract, #N)` value on-chain
rather than an opaque trap string.

Source of truth: [`contracts/escrow/src/errors.rs`](../src/errors.rs)

| Variant | Discriminant | Raised when |
|---|---|---|
| `EscrowNotFound` | `#1` | No escrow exists with the given ID |
| `NotActive` | `#2` | The escrow is not in a state that allows this action |
| `Unauthorized` | `#3` | The caller is not authorized to perform this action on this escrow |
| `TooEarly` | `#4` | `release()` was called by a non-depositor before release_time |
| `InvalidAmount` | `#5` | `deposit()` was called with a zero or negative amount |
| `InvalidArbiter` | `#6` | `deposit()`'s arbiter is the same address as the depositor or recipient |

## Live-triggered example

Verified on testnet (2026-11-27) against contract
[`CCGQMS7JYMK45A3AVNEY2WWGZ4SPJEVVGGNVZP76DTYENM6V57OOBXHL`](https://stellar.expert/explorer/testnet/contract/CCGQMS7JYMK45A3AVNEY2WWGZ4SPJEVVGGNVZP76DTYENM6V57OOBXHL)
(see [ADDRESSES.md](../../../ADDRESSES.md)):

Calling `deposit()` with `arbiter == depositor` returns:

```
Error(Contract, #6)   →  InvalidArbiter
```
