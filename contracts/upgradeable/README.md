# Upgradeable contract

This contract demonstrates admin-controlled Soroban WASM upgrades and versioned state migrations. An upgrade replaces the current contract WASM; the admin then calls `migrate` to apply the new version's migration logic. Both operations require admin authorization.

## Public functions

- `initialize(env: Env, admin: Address)`: Set the admin and initialize the stored version to `1`. This can only be called once.
- `upgrade(env: Env, new_wasm_hash: BytesN<32>)`: Replace the current contract's WASM with the code identified by the supplied hash. Requires admin authorization; call `migrate` after the upgrade.
- `migrate(env: Env)`: Run any pending state migrations and store the resulting version. Requires admin authorization and is idempotent. In the current implementation, migration advances version `1` to `2` without changing stored state.
- `version(env: Env) -> u32`: Return the current stored version.
- `admin(env: Env) -> Address`: Return the current admin address.
- `transfer_admin(env: Env, current_admin: Address, new_admin: Address)`: Transfer admin rights. The `current_admin` argument must authorize the call and match the stored admin.

## Usage

For example, a deployment can initialize the contract, then transfer administration to a governance address:

```rust
let client = UpgradeableContractClient::new(&env, &contract_id);
client.initialize(&admin);
assert_eq!(client.version(), 1);

client.transfer_admin(&admin, &governance);
assert_eq!(client.admin(), governance);
```

For an actual upgrade, the admin supplies the new WASM hash to `upgrade`, then calls `migrate` using the upgraded contract. The migration code and version should be updated alongside each new contract release.
