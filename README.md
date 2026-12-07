# defi-estate-contract

[![Contracts CI](https://github.com/defi-estate/defi-estate-contract/actions/workflows/contracts-ci.yml/badge.svg)](https://github.com/defi-estate/defi-estate-contract/actions/workflows/contracts-ci.yml)

Soroban smart contracts for [defi-estate](https://github.com/defi-estate), a real estate tokenization and rental yield platform on Stellar. Each property is split into whole-number shares held by KYC-reviewed investors, and rental income is paid out to those holders in a stablecoin such as USDC.

## Contracts

| Crate | Purpose |
| --- | --- |
| [`contracts/property-factory`](contracts/property-factory) | deploys a token and a distributor for each property in one call and keeps an on-chain registry of every property |
| [`contracts/property-token`](contracts/property-token) | capped, whitelist-gated share token for one property (0 decimals, SEP-41 compatible) |
| [`contracts/yield-distributor`](contracts/yield-distributor) | holds rental income in a payout asset and lets holders claim their share |

Full interface, errors, events and storage layout: [docs/contracts.md](docs/contracts.md).

## How it fits together

```
                 admin key (held by defi-estate-backend)
                                │
             create_property    │   whitelist · mint · distribute · reclaim
      ┌─────────────────────────┼──────────────────────────────┐
      ▼                         ▼                              ▼
┌──────────────────┐  deploys  ┌────────────────┐  is_whitelisted  ┌───────────────────┐
│ property-factory │ ────────▶ │ property-token │ ◀─────────────── │ yield-distributor │
│   (registry)     │ ────────────────────────────────────────────▶ │  (payout asset)   │
└──────────────────┘  deploys  └────────────────┘                  └───────────────────┘
                                        ▲                                   ▲
                                        │ transfer · approve                │ claim · claim_to
                                        └──────── investor wallets ─────────┘
                                             (defi-estate-frontend)
```

- **Admin actions** (whitelisting, minting, distributing, freezing, recovery, upgrades) are signed by the API in [defi-estate-backend](https://github.com/defi-estate/defi-estate-backend), which holds the admin key.
- **Investor actions** (transfers, approvals, claims) are signed with a Stellar wallet in [defi-estate-frontend](https://github.com/defi-estate/defi-estate-frontend).
- **Payout amounts** are computed off-chain by the API from a balance snapshot and passed to `distribute`, so share transfers stay cheap and carry no reward bookkeeping.

## Key rules

- **Shares** are capped at `max_supply`, can only be held by whitelisted accounts, and can be limited per holder (`set_max_per_holder`). The admin can pause the token, freeze a single account, or `recover` shares to a new address for an investor who lost their wallet.
- **Distributions** credit at most **16 recipients per call** (`MAX_ALLOCATIONS`), which keeps each transaction inside Soroban's ledger-entry limits. The API splits larger payouts into several calls; each call is a round with an on-chain `RoundInfo` audit record.
- **Unclaimed yield** can be returned to the admin with `reclaim` once the claim window (`claim_window_secs`) has passed since the holder's last credit.
- **Admin changes** are two-step (`propose_admin` then `accept_admin`) on every contract, and every contract can be upgraded in place by its admin.
- **Storage** stays alive for about 30 days per touch; anyone can call the permissionless `bump(accounts)` to extend it. See [TTL bumps](docs/contracts.md#ttl-bumps).

## Requirements

- Rust stable with the `wasm32v1-none` target: `rustup target add wasm32v1-none`
- [Stellar CLI](https://developers.stellar.org/docs/tools/cli) for building, deploying and generating bindings
- Optional: [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny) (`cargo install cargo-deny`) for `make check`, and `jq` for the deploy script

Do not build for `wasm32-unknown-unknown`: on recent toolchains it emits reference types that the Soroban VM rejects.

## Commands

```bash
make check     # fmt, wasm build, clippy -D warnings, tests, cargo-deny (same as CI)
make test      # wasm build, then cargo test
make build     # optimized wasm via scripts/build-contracts.sh
make fix       # cargo fmt
```

The tests load the built contracts from `target/wasm32v1-none/release` (the factory deploys the real child contracts, and the upgrade tests install a real wasm), so build the wasm before running `cargo test` directly:

```bash
cargo build --target wasm32v1-none --release
cargo test
```

Built contracts are about 22 KB (factory), 31 KB (token) and 30 KB (distributor); CI fails any contract over the 128 KiB limit.

## Testing

Each crate has unit tests in `src/test.rs` covering success and failure paths (auth, typed errors, limits). `property-token` and `yield-distributor` also have property-based tests in `src/proptests.rs`:

- `property-token`: after any random sequence of mints and transfers, `total_supply` equals the sum of balances and never exceeds `max_supply`.
- `yield-distributor`: after any random sequence of distributions, claims and reclaims, the payout balance the contract holds equals `total_distributed - total_claimed - total_reclaimed` and the sum of every holder's `claimable`.

A budget test distributes to `MAX_ALLOCATIONS` recipients and fails if the call would exceed the network's ledger-entry, CPU or memory limits.

### Coverage

CI measures line coverage with [`cargo-llvm-cov`](https://github.com/taiki-e/cargo-llvm-cov) and fails below **85%**. The `lcov.info` report is uploaded as the `coverage-lcov` artifact. To run it locally:

```bash
cargo install cargo-llvm-cov
cargo build --target wasm32v1-none --release
cargo llvm-cov --workspace --summary-only
```

## Deploy

```bash
stellar keys generate --global admin --network testnet --fund
./scripts/deploy-contracts.sh admin <property-uuid> "Lekki Garden Shares" LKGS 10000 <usdc-sac-id> testnet
```

Record the printed IDs in `deployments/<network>.json`.

## TypeScript bindings

Every CI run generates TypeScript client bindings for both contracts from the built wasm and uploads them as a workflow artifact named `contract-bindings`. The artifact contains one package per contract:

```
bindings/
├── property-token/
└── yield-distributor/
```

### Download the artifact

From the GitHub UI, open the workflow run for the commit you want (Actions → **Contracts CI** → the run) and download the `contract-bindings` artifact. With the [GitHub CLI](https://cli.github.com/):

```bash
# latest run on the current branch
gh run download --name contract-bindings --dir ./contract-bindings

# or a specific run
gh run download <run-id> --name contract-bindings --dir ./contract-bindings
```

### Generate locally

You can also produce the bindings yourself after a wasm build:

```bash
stellar contract build
stellar contract bindings typescript \
  --wasm target/wasm32v1-none/release/property_token.wasm \
  --output-dir bindings/property-token --overwrite
stellar contract bindings typescript \
  --wasm target/wasm32v1-none/release/yield_distributor.wasm \
  --output-dir bindings/yield-distributor --overwrite
```

### Copy into the other repos

The generated packages are self-contained npm packages. Copy the folder for the contract you need into the consuming repo, for example:

```bash
# frontend: read-only clients for the webapp
cp -R contract-bindings/property-token    ../defi-estate-frontend/src/contracts/property-token
cp -R contract-bindings/yield-distributor ../defi-estate-frontend/src/contracts/yield-distributor

# backend: clients used by the admin API
cp -R contract-bindings/property-token    ../defi-estate-backend/src/contracts/property-token
cp -R contract-bindings/yield-distributor ../defi-estate-backend/src/contracts/yield-distributor
```

Then install and import them like any local package:

```bash
# in the consuming repo, from the directory containing the copied package
npm install ./src/contracts/property-token
```

```ts
import { Client as PropertyTokenClient } from "./contracts/property-token";
import { Client as YieldDistributorClient } from "./contracts/yield-distributor";
```

Commit the copied packages (or vendor them via your package manager) so the frontend and backend stay in sync with the deployed contract version. Regenerate and re-copy whenever the contract interface changes.