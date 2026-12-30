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

## Live on testnet

Deployed on Stellar **testnet** with demo properties. No real assets are involved, and payouts use testnet XLM. All IDs are in [`deployments/testnet.json`](deployments/testnet.json).

| Contract | Testnet ID |
| --- | --- |
| Factory | [`CDTM…VEKH`](https://stellar.expert/explorer/testnet/contract/CDTMPQLN2UB2F3DBRBLQACTUBRKPS52SCQTZXDVC2XI2DA3AYBCGVEKH) |
| Sunset Apartments token | [`CAZ6…BAIP`](https://stellar.expert/explorer/testnet/contract/CAZ6AXA22KQT56OM2H4CS53UGYA53UY5AZZK6WP3BHYCYXTLMKKIBAIP) |
| Sunset Apartments distributor | [`CBSY…6YO6`](https://stellar.expert/explorer/testnet/contract/CBSY3QJQPYCGBKA7YF4XQXEVJ47D24Q6BJXOF7DYXANRABQG7E3N6YO6) |

The whole flow, run once against that deployment by the maintainers' demo accounts:

1. [Whitelist the investor](https://stellar.expert/explorer/testnet/tx/88f30ae4c9b0aeb25d4261e85a03cfea0712ffa3d0cfc60d3f0c3f40d55191e9)
2. [Mint 6,500 of 10,000 shares](https://stellar.expert/explorer/testnet/tx/7c5255919417a81e53ce192512db46b04123982ae6e6b71ad98dcfe8a71de15d)
3. [Distribute 25 XLM of yield](https://stellar.expert/explorer/testnet/tx/82e2f2be9b3b7dbe9ec8ee14a3841e696b63a03b02da3ed5d92eda4cf17b9182)
4. [Claim it as the investor](https://stellar.expert/explorer/testnet/tx/46ddd0a88736fc981e3110744526933bc6834197483d957efce145d855e02070)

The contracts have not been audited. Do not use them with real funds.

## Deploy

```bash
stellar keys generate --global admin --network testnet --fund
./scripts/deploy-contracts.sh admin <property-uuid> "Lekki Garden Shares" LKGS 10000 <usdc-sac-id> testnet [claim-window-secs]
```

The script builds the contracts, uploads the token and distributor wasm, deploys the factory (or reuses the one recorded in `deployments/<network>.json` and points it at the new wasm), then calls `create_property`. It records the factory ID and the property's token and distributor IDs in `deployments/<network>.json`. The claim window defaults to one year.

Copy the recorded IDs into `src/shared/contracts/contracts.<network>.json` in both the frontend and backend repos. To upgrade a deployed contract in place, follow [Upgrading a deployed contract](docs/contracts.md#upgrading-a-deployed-contract).

## TypeScript bindings

Every CI run generates TypeScript client bindings for all three contracts and uploads them as the `contract-bindings` artifact:

```
bindings/
├── property-factory/
├── property-token/
└── yield-distributor/
```

Download them with the [GitHub CLI](https://cli.github.com/):

```bash
gh run download --name contract-bindings --dir ./contract-bindings            # latest run on this branch
gh run download <run-id> --name contract-bindings --dir ./contract-bindings   # a specific run
```

Or generate them locally after a wasm build:

```bash
stellar contract build
for c in property_factory property_token yield_distributor; do
  stellar contract bindings typescript \
    --wasm "target/wasm32v1-none/release/$c.wasm" \
    --output-dir "bindings/${c//_/-}" --overwrite
done
```

Each package is a self-contained npm package. Copy the ones you need into the consuming repo and install them as local packages:

```bash
cp -R contract-bindings/property-token ../defi-estate-frontend/src/contracts/property-token
cd ../defi-estate-frontend && npm install ./src/contracts/property-token
```

```ts
import { Client as PropertyTokenClient } from "./contracts/property-token";
```

Regenerate and re-copy them whenever a contract interface changes, so the frontend and backend stay in sync with the deployed version.

## Repository layout

```
contracts/
  property-factory/    factory and registry
  property-token/      share token
  yield-distributor/   rental yield payouts
deployments/           deployed contract IDs per network
docs/contracts.md      interface reference
scripts/               build and deploy scripts
deny.toml              dependency license and advisory policy
```

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) and, if you are a coding agent, [CLAUDE.md](CLAUDE.md). In short: one logical change per commit using [Conventional Commits](https://www.conventionalcommits.org/), tests for every new behavior including failure paths, and `make check` passing before you open a pull request. If a public function's signature changes, update `docs/contracts.md` and tell the frontend and backend repos.

Never commit secret keys or seed phrases. Report vulnerabilities privately to the maintainers.

## Related repositories

- [defi-estate-frontend](https://github.com/defi-estate/defi-estate-frontend): Next.js webapp for investors
- [defi-estate-backend](https://github.com/defi-estate/defi-estate-backend): Elysia API that holds the admin key and signs whitelist, mint and distribute calls
