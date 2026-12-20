# AccessControlError codes

Every explicit panic in the access-control contract goes through `panic_with_error!`,
so a failed invocation surfaces a matchable `Error(Contract, #N)` value on-chain
rather than an opaque trap string.

Source of truth: [`contracts/access-control/src/errors.rs`](../src/errors.rs)

| Variant | Discriminant | Raised when |
|---|---|---|
| `NotSuperAdmin` | `#1` | Caller does not hold the super-admin role |
| `NotRoleAdmin` | `#2` | Caller does not hold the admin role for the target role |
| `RoleAdminNotSet` | `#3` | No admin role has been configured for the target role |
| `AlreadyInitialized` | `#4` | `initialize()` has already been called on this contract |

## Live-triggered example

Verified on testnet (2026-11-27) against contract
[`CCF5S7HUKGMU2EPKPWAZKX64W44UHLGXWPDQWUUUT62W6JQ5QSN7MI52`](https://stellar.expert/explorer/testnet/contract/CCF5S7HUKGMU2EPKPWAZKX64W44UHLGXWPDQWUUUT62W6JQ5QSN7MI52)
(see [ADDRESSES.md](../../../../ADDRESSES.md)):

Calling `grant_role()` for a role that has no admin role configured returns:

```
Error(Contract, #3)   →  RoleAdminNotSet
```
