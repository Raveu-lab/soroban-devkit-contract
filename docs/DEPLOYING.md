# Verifying a deployed contract matches this source — `docs/DEPLOYING.md`

Every contract in this repo is deployed on Stellar testnet, and
[`ADDRESSES.md`](../ADDRESSES.md) is the single source of truth for which
contract ID is live. This page is the other half of that trust story: how
to check, from nothing but a git commit of this repository, that the wasm
actually running at one of those addresses is byte-for-byte the wasm this
repository's source produces. The process is a reproducible build plus a
hash comparison, and every command below is a real `stellar` CLI command
verified against `stellar 28.1.0`.

## Why the wasm hash is the thing to compare

A Soroban deployment binds the contract instance to the SHA-256 hash of
the wasm it executes — not to a branch name, a tag, or a commit SHA. Two
independent tools compute that one number:

- On the chain side, the wasm code entry is keyed by its SHA-256 hash, and
  the deployed instance's executable references that hash. It is what
  `stellar contract info hash --contract-id <ID> ...` reads back.
- On the source side, the deployment pipeline hashes the exact artifact it
  built and installed. It is what
  `stellar contract info hash --wasm <file>` computes.

If those two hashes are equal, the deployed contract is running the bytes
the named build produced. If they differ, nothing else about the deploy
matters — the address is not running that source.

## Step 1 — Build reproducibly from a chosen commit

The build toolchain is the usual rustup-managed one this repo already
documents: Rust stable and the `wasm32v1-none` target, plus the
`stellar` CLI (see the root [README.md](../README.md) prerequisites).
`stellar contract build` wraps cargo and applies the wasm-oriented flags
consistently, which is the point — the same command, run by anyone,
against the same commit, must produce the same bytes:

```bash
git clone https://github.com/Raveu-lab/soroban-devkit-contract
cd soroban-devkit-contract
git checkout <commit>
stellar contract build --package soroban-escrow --locked
```

- `--package` selects one contract crate from the workspace (e.g.
  `soroban-escrow`, `soroban-token`); omit it to build all nine, each into
  its own artifact. The crate names to use are each contract's
  `Cargo.toml` `[package] name`.
- `--locked` asserts `Cargo.lock` is unchanged by the build, so every
  dependency is pinned to the versions recorded at that commit — the
  precondition for anyone else reproducing the same bytes.
- The artifact lands at
  `target/wasm32v1-none/release/<package>.wasm`, the same path the
  workspace's plain `cargo build --target wasm32v1-none --release`
  produces; the CLI applies the equivalent flags for you.

For full build-to-build reproducibility, pin the toolchain too
(`rust-toolchain.toml` or a known rustc version) — differing rustc or
dependency versions are the usual cause of a hash mismatch that is not a
real source change. When toolchain drift is unavoidable, the same CLI
offers a containerized build that runs against a pinned image instead of
the host toolchain:

```bash
stellar contract build --package soroban-escrow --locked \
  --image docker.io/stellar/stellar-cli:28.1.0 --pull
```

Reproducible-source archives for a commit also exist —
`stellar contract build archive` generates or inspects the source archive
a build came from — but hash verification against a deployed instance
needs only the built wasm itself.

## Step 2 — Hash the built wasm

```bash
stellar contract info hash --wasm target/wasm32v1-none/release/soroban-escrow.wasm
```

This prints the SHA-256 hash of the artifact from step 1.

## Step 3 — Read the deployed contract's wasm hash

Point the CLI at the network and the contract ID from
[`ADDRESSES.md`](../ADDRESSES.md):

```bash
stellar contract info hash --contract-id <ID> \
  --rpc-url https://soroban-testnet.stellar.org:443 \
  --network-passphrase 'Test SDF Network ; September 2015'
```

The flags are mutually exclusive with `--wasm`; this form queries the live
ledger entry for the contract's code hash. The same command against
mainnet uses that network's RPC URL and passphrase. (Stellar Asset
Contract addresses have no wasm and therefore no hash; the command errors
for a SAC, correctly.)

## Step 4 — Compare

The two outputs are plain SHA-256 hex strings; equality is the
verification. If they match, the deployed instance executes exactly the
artifact your checkout of that commit built. If they do not match, either
the deployed build came from a different commit, or the reproduction
environment differed (rustc or dependency drift) — re-check step 1's
pinning before concluding the deployment is wrong.

The deployed-per-contract history that pairs with this check — which
commit each address was built from, and when it was replaced — is
recorded per redeploy in [`ADDRESSES.md`](../ADDRESSES.md), and contract
IDs there resolve the `<ID>` used above.

## Shortcut: hashes without hashing anything yourself

The wasm hash of a deployed contract can also be read through the CLI's
broader `stellar contract info` family (`interface`, `meta`, `build`) and
in Stellar Laboratory's contract explorer, which displays the wasm hash
alongside the repository it came from. Any of these yields the same
on-chain hash; the build-and-compare steps above are what tie it back to
a specific commit of this source.
