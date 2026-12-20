# MultisigError codes

Every explicit panic in the multisig contract goes through `panic_with_error!`,
so a failed invocation surfaces a matchable `Error(Contract, #N)` value on-chain
rather than an opaque trap string.

Source of truth: [`contracts/multisig/src/errors.rs`](../src/errors.rs)

| Variant | Discriminant | Raised when |
|---|---|---|
| `AlreadyInitialized` | `#1` | `initialize()` has already been called on this contract |
| `InvalidThreshold` | `#2` | `threshold` is zero or greater than the number of signers |
| `NotSigner` | `#3` | Caller is not in the signers list |
| `ProposalNotFound` | `#4` | No proposal exists with the given ID |
| `AlreadyExecuted` | `#5` | The proposal has already been executed |
| `InsufficientApprovals` | `#6` | Not enough signers have approved the proposal yet |
| `DuplicateSigner` | `#7` | The signers list passed to `initialize()` contains the same address twice |
| `InvalidAmount` | `#8` | `propose()` was called with a zero or negative amount |

## Live-triggered example

Verified on testnet (2026-11-27) against contract
[`CDZNH3VIJXIFINLQFUVU7NLUPSMRX7C6YHWRLOKWW2OC6BWBGOPOAFJE`](https://stellar.expert/explorer/testnet/contract/CDZNH3VIJXIFINLQFUVU7NLUPSMRX7C6YHWRLOKWW2OC6BWBGOPOAFJE)
(see [ADDRESSES.md](../../../../ADDRESSES.md)):

Calling `propose()` from an address that is not in the signers list returns:

```
Error(Contract, #3)   →  NotSigner
```
