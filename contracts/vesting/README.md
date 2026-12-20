# vesting

Linear token vesting with a cliff. A depositor locks tokens for a beneficiary that vest linearly from `start_time` over `vesting_duration` seconds. Nothing is claimable until `cliff_duration` has elapsed — once the cliff passes, whatever has accrued since `start_time` becomes claimable at once. The depositor can revoke at any time before full vesting: the beneficiary receives whatever has vested so far, and the unvested remainder is refunded to the depositor.

## Public functions

### `create_vesting(env, depositor, beneficiary, token, total_amount, start_time, cliff_duration, vesting_duration) → u32`

Creates a new vesting schedule. `depositor` must authorize the call; the contract immediately pulls `total_amount` of `token` from the depositor's balance into its own custody. Returns the new schedule's integer ID.

- `total_amount` must be positive.  
- `vesting_duration` must be greater than zero.  
- `cliff_duration` must not exceed `vesting_duration`.

Panics with `InvalidTotalAmount` (#4) if `total_amount ≤ 0`.  
Panics with `InvalidVestingDuration` (#5) if `vesting_duration` is 0.  
Panics with `CliffExceedsDuration` (#7) if `cliff_duration > vesting_duration`.

### `claim(env, caller, id) → i128`

Transfers whatever has vested and not yet been claimed to the beneficiary. Only the beneficiary may call this. Returns the amount transferred.

Panics with `Unauthorized` (#2) if `caller` is not the beneficiary.  
Panics with `AlreadyRevoked` (#3) if the schedule has been revoked.  
Panics with `NothingToClaim` (#6) if nothing new has vested since the last claim.

### `revoke(env, caller, id)`

Revokes the schedule. Only the depositor may call this. Pays the beneficiary any vested-but-unclaimed amount, then refunds the unvested remainder to the depositor. After revocation no further claims accrue.

Panics with `Unauthorized` (#2) if `caller` is not the depositor.  
Panics with `AlreadyRevoked` (#3) if the schedule has already been revoked.

### `vested_amount(env, id) → i128`

Returns how much of the schedule has vested as of the current ledger timestamp, regardless of how much has already been claimed.

Panics with `ScheduleNotFound` (#1) if no schedule exists with that ID.

### `get_schedule(env, id) → VestingSchedule`

Returns the full state of a vesting schedule: depositor, beneficiary, token, `total_amount`, `claimed_amount`, `start_time`, `cliff_duration`, `vesting_duration`, and `revoked` flag.

Panics with `ScheduleNotFound` (#1) if no schedule exists with that ID.

## Usage example

```rust
// Lock 1_000_000 tokens for beneficiary; 250-second cliff, 1_000-second total vest
let id = client.create_vesting(
    &depositor,
    &beneficiary,
    &token,
    &1_000_000,
    &0,        // start_time (seconds, 0 = now on a fresh ledger)
    &250,      // cliff_duration: nothing claimable before 250 s
    &1_000,    // vesting_duration: 100% vested at 1_000 s
);

// Before the cliff: nothing to claim
// env.ledger().set_timestamp(249);
// client.claim(&beneficiary, &id); // panics NothingToClaim

// At the cliff: 250/1_000 * 1_000_000 = 250_000 tokens released at once
env.ledger().set_timestamp(250);
let claimed = client.claim(&beneficiary, &id); // 250_000

// Depositor revokes mid-way; beneficiary gets vested share, depositor gets the rest
env.ledger().set_timestamp(500);
client.revoke(&depositor, &id);
// beneficiary receives 250_000 (500_000 vested − 250_000 already claimed)
// depositor receives 500_000 (the unvested remainder)
```

## Events

| Topic             | Data                              | Emitted by        |
|-------------------|-----------------------------------|-------------------|
| `created`, depositor | `(id, beneficiary, total_amount)` | `create_vesting` |
| `claimed`, caller    | `(id, amount)`                    | `claim`          |
| `revoked`, caller    | `(id, remainder)`                 | `revoke`         |
