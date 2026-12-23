# DaoVotingError codes

Every explicit panic in the dao-voting contract goes through `panic_with_error!`,
so a failed invocation surfaces a matchable `Error(Contract, #N)` value on-chain
rather than an opaque trap string.

Source of truth: [`contracts/dao-voting/src/errors.rs`](../src/errors.rs)

| Variant | Discriminant | Raised when |
|---|---|---|
| `ProposalNotFound` | `#1` | No proposal exists with the given ID |
| `AlreadyVoted` | `#2` | The caller already voted on this proposal |
| `NotActive` | `#3` | The proposal is not Active (already finalized) |
| `WrongPhase` | `#4` | Voting or finalizing was attempted at the wrong time relative to the deadline |
| `InvalidVotingDuration` | `#5` | `propose()` was called with a zero voting_duration |

## Live-triggered example

Verified on testnet (2026-11-27) against contract
[`CB26D7WSZZOHN2BK6HSRPYPRZ6CLLOODYZZXPNJTNE73PLSK34TTTZZ2`](https://stellar.expert/explorer/testnet/contract/CB26D7WSZZOHN2BK6HSRPYPRZ6CLLOODYZZXPNJTNE73PLSK34TTTZZ2)
(see [ADDRESSES.md](../../../ADDRESSES.md)):

Calling `propose()` with `voting_duration: 0` returns:

```
Error(Contract, #5)   →  InvalidVotingDuration
```
