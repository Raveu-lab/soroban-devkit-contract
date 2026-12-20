# Oracle contract

The oracle stores the latest published price for each asset symbol. Its admin is the only address that can publish prices; any caller can read a price and check its age. Prices are stored as caller-defined fixed-point `i128` values, and the contract does not impose a unit or decide whether a price is acceptable for a particular use.

## Public functions

- `initialize(env: Env, admin: Address)`: Set the admin. This can only be called once.
- `set_price(env: Env, asset: Symbol, price: i128)`: Publish a positive price for an asset, timestamped with the current ledger time. Requires admin authorization.
- `get_price(env: Env, asset: Symbol) -> PriceData`: Return the latest price and its publication timestamp. Fails if no price has been published for the asset.
- `is_stale(env: Env, asset: Symbol, max_age: u64) -> bool`: Return whether the latest price is older than `max_age` seconds. The check is strictly greater than `max_age`; it fails if no price has been published.
- `admin(env: Env) -> Address`: Return the configured admin address.

`PriceData` contains `price: i128` and `timestamp: u64`, where the timestamp is the ledger time in seconds.

## Usage

With the generated Soroban client, an application can initialize the feed, publish a price, and read it:

```rust
let client = OracleContractClient::new(&env, &contract_id);
client.initialize(&admin);

let asset = Symbol::new(&env, "BTC");
client.set_price(&asset, &42_500);

let latest = client.get_price(&asset);
assert_eq!(latest.price, 42_500);
assert!(!client.is_stale(&asset, &60));
```

The client must authorize `set_price` as the configured admin. Consumers should choose the price unit and maximum acceptable age for their own application.
