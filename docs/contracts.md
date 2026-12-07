# Smart contracts

Rust/Soroban workspace in this repository (`soroban-sdk` 26). One `property-token` and one `yield-distributor` are deployed per property, both created through the `property-factory` contract, which keeps an on-chain registry of properties.

## property-token

Capped, whitelist-gated share token with 0 decimals.

| Function                                                                                                        | Auth     | Notes                                   |
| --------------------------------------------------------------------------------------------------------------- | -------- | --------------------------------------- |
| `__constructor(admin, property_id, name, symbol, max_supply)`                                                   | deployer | `max_supply` = number of shares         |
| `set_whitelisted(account, allowed)`                                                                             | admin    | KYC-reviewed holders only               |
| `mint(to, amount)`                                                                                              | admin    | `to` must be whitelisted; supply capped |
| `burn(from, amount)`                                                                                            | admin    | reduces holder balance and total supply |
| `transfer(from, to, amount)`                                                                                    | `from`   | `to` must be whitelisted                |
| `approve(from, spender, amount, expiration_ledger)`                                                             | `from`   | allowance expires at `expiration_ledger`; a non-zero amount needs a future ledger |
| `transfer_from(spender, from, to, amount)`                                                                      | `spender`| `to` must be whitelisted                |
| `burn_from(spender, from, amount)`                                                                              | `spender`| spends allowance, reduces supply        |
| `pause()`                                                                                                       | admin    | blocks `mint`, `transfer` and `transfer_from` |
| `unpause()`                                                                                                     | admin    |                                         |
| `set_max_per_holder(max_per_holder: Option<i128>)`                                                              | admin    | caps shares per holder; `None` removes the cap |
| `freeze(account)`                                                                                               | admin    | blocks `transfer` from and to `account` |
| `unfreeze(account)`                                                                                             | admin    |                                         |
| `recover(from, to, amount)`                                                                                     | admin    | moves shares after off-chain identity check; `to` must be whitelisted |
| `propose_admin(new_admin)`                                                                                      | admin    | starts two-step admin transfer          |
| `accept_admin()`                                                                                                | new admin| completes admin transfer                |
| `cancel_admin_proposal()`                                                                                       | admin    | clears the pending admin                |
| `upgrade(new_wasm_hash)`                                                                                        | admin    | in-place wasm upgrade                   |
| `bump(accounts)`                                                                                                | none     | extends instance TTL and each holder's balance TTL |
| `balance`, `total_supply`, `max_supply`, `max_per_holder`, `is_whitelisted`, `is_frozen`, `name`, `symbol`, `decimals`, `property_id`, `admin`, `allowance`, `is_paused`, `pending_admin` | none     | views                                   |
| `version`                                                                                                       | none     | crate version constant                  |

Errors (code): `InvalidAmount` (1), `NotWhitelisted` (2), `InsufficientBalance` (3), `MaxSupplyExceeded` (4), `Overflow` (5), `Paused` (6), `HolderLimitExceeded` (7), `AccountFrozen` (8), `InsufficientAllowance` (9), `NoPendingAdmin` (10), `InvalidExpiration` (11).

Events: `Mint`, `Burn`, `Transfer`, `Approve`, `WhitelistUpdated`, `Paused`, `Unpaused`, `MaxPerHolderChanged`, `AccountFrozen`, `AccountUnfrozen`, `Recovered`, `AdminProposed`, `AdminChanged`, `AdminProposalCancelled`, `Upgraded`.

### Per-holder limit

`set_max_per_holder` sets an optional cap on the number of shares a single holder may own. When set, `mint` and `transfer` check the recipient's balance after the operation and fail with `HolderLimitExceeded` if it would exceed the cap. Passing `None` removes the limit. The current value is returned by `max_per_holder()`; changing it emits a `MaxPerHolderChanged` event.

### Frozen accounts

`freeze(account)` and `unfreeze(account)` let the admin block a single holder without pausing the whole token. A frozen account cannot send or receive shares: `transfer` (and `transfer_from`) fail with `AccountFrozen` when either side is frozen. Other holders are unaffected. `is_frozen(account)` reports the current state. Freezing emits `AccountFrozen` and unfreezing emits `AccountUnfrozen`.

### Admin recovery

`recover(from, to, amount)` lets the admin move shares from a holder's address to a new address, for investors who lose access to their wallet. It requires admin auth only (no `from` auth) and `to` must be whitelisted. `total_supply` is unchanged. Each recovery emits a distinct `Recovered { from, to, amount }` event so it is visible in audits.

Off-chain approval process before calling `recover`:

1. The investor contacts the operator and proves their identity through the same KYC process used at onboarding (for example government ID plus a video call or signed attestation).
2. The operator verifies the request against its records and obtains the required internal sign-off (compliance/legal) for the recovery.
3. The operator whitelists the investor's new address with `set_whitelisted`.
4. The admin invokes `recover(from, to, amount)` with the old and new addresses and the full share balance.
5. The `Recovered` event is recorded and reconciled against the off-chain approval ticket.

## yield-distributor

Holds rental income in a payout asset (for example a USDC Stellar Asset Contract) and lets holders claim it.

| Function                                                                                                        | Auth     | Notes                                                                   |
| --------------------------------------------------------------------------------------------------------------- | -------- | ----------------------------------------------------------------------- |
| `__constructor(admin, payout_token, share_token, claim_window_secs)`                                            | deployer | `share_token` is the property-token used for the whitelist check        |
| `distribute(allocations: Map<Address, i128>)`                                                                   | admin    | pulls the sum from admin, credits each holder, max 16 entries per call; every recipient must be whitelisted on the share token |
| `claim(holder)`                                                                                                 | holder   | pays everything owed to `holder`                                        |
| `claim_to(holder, destination)`                                                                                 | holder   | pays everything owed to `destination`                                   |
| `reclaim(holder)`                                                                                               | admin    | returns an unclaimed balance to the admin once `claim_window_secs` has passed since the holder's last credit |
| `set_claim_window(claim_window_secs)`                                                                           | admin    | changes the reclaim deadline for current and future balances            |
| `propose_admin(new_admin)`                                                                                      | admin    | starts two-step admin transfer                                          |
| `accept_admin()`                                                                                                | new admin| completes admin transfer                                                |
| `cancel_admin_proposal()`                                                                                       | admin    | clears the pending admin                                                |
| `upgrade(new_wasm_hash)`                                                                                        | admin    | in-place wasm upgrade                                                   |
| `bump(accounts)`                                                                                                | none     | extends instance TTL and each account's claimable TTL                   |
| `claimable`, `round`, `round_info`, `total_distributed`, `total_claimed`, `total_reclaimed`, `claim_window_secs`, `payout_token`, `share_token`, `admin`, `pending_admin` | none     | views                                                                   |
| `version`                                                                                                       | none     | crate version constant                                                  |

Errors (code): `InvalidAmount` (1), `InvalidAllocations` (2), `NothingToClaim` (3), `Overflow` (4), `RecipientNotWhitelisted` (5), `ClaimWindowOpen` (6), `NoPendingAdmin` (7).

Events: `Distributed`, `Claimed`, `Reclaimed`, `ClaimWindowChanged`, `AdminProposed`, `AdminChanged`, `AdminProposalCancelled`, `Upgraded`.

Invariant (checked by the proptest in `src/proptests.rs`): the payout balance the contract holds equals `total_distributed - total_claimed - total_reclaimed`, which equals the sum of every holder's `claimable`.

Allocations are computed off-chain by the API from a balance snapshot, which keeps share transfers cheap and avoids per-transfer reward bookkeeping.

`claim_to` lets a holder direct their payout to another address they control (for example a hot wallet or exchange deposit address) while keeping shares in a cold wallet. It requires `holder` auth and zeroes the holder's claimable balance, exactly like `claim`. The `Claimed` event includes both `holder` and `destination` so payouts can be traced to the receiving account.

### Per-round audit records

Every `distribute` call stores a summary of the round so payouts can be verified on-chain without indexing events:

```rust
pub struct RoundInfo {
    pub total: i128,      // amount distributed in this round
    pub recipients: u32,  // number of allocations in the round
    pub ledger: u32,      // ledger sequence at distribution
    pub timestamp: u64,   // ledger timestamp at distribution
}
```

The record is written to persistent storage under `DataKey::RoundInfo(u32)` (the round number, matching the value returned by `round()`), and its TTL is extended like other persistent entries. `round_info(round)` returns `Some(RoundInfo)` for a past round and `None` for an unknown round.

### Distribution budget

`MAX_ALLOCATIONS` is **16** recipients per `distribute` call. The binding constraint is not CPU but the per-transaction ledger-entry limits: each recipient touches about five entries (its whitelist entry on the share token, its `Claimable` and `LastCredit` entries, and related reads), on top of roughly 15 fixed entries, against a network limit of 100 footprint entries and 50 written entries. Seventeen recipients is the hard maximum; 16 leaves headroom.

The budget test in `contracts/yield-distributor/src/test.rs` distributes to `MAX_ALLOCATIONS` recipients. The test host enforces the ledger-entry limits, and the test also asserts CPU and memory stay below 80% of the network limits. Measured for 16 recipients:

| Metric              | 16 recipients |
| ------------------- | ------------- |
| CPU instructions    | ~4.2M         |
| Memory (bytes)      | ~1.3M         |
| Footprint entries   | 95 of 100     |

Larger payouts are split by the API into several `distribute` calls; each call is its own round. If the test fails, lower `MAX_ALLOCATIONS` rather than raising the limits.

## TTL bumps

Soroban archives entries whose TTL runs out; restoring an archived entry costs extra and requires a separate transaction. Both contracts expose a permissionless `bump(accounts: Vec<Address>)` that extends the TTL of the contract instance and of the per-account entry (`Balance(account)` in `property-token`, `Claimable(account)` in `yield-distributor`). It requires no auth, so anyone can keep state alive.

The backend should call `bump` from a scheduled job:

- Periodically (well before the ~30 day TTL expires) for the instance and for every active holder, so balances and unclaimed payouts never archive.
- After long periods of inactivity (for example a property with no transfers or claims for weeks), and before any operation that reads many holder entries.
- Batch accounts into several calls if the list is large; each call extends only the entries it is given plus the instance.

## property-factory

Deploys a `property-token` and a `yield-distributor` for a property in a single call and keeps a registry of every property it created. The wasm hashes of both child contracts are stored at construction time and used with `env.deployer().with_current_contract(salt).deploy_v2(hash, constructor_args)`.

| Function                                                                                                        | Auth      | Notes                                                                                  |
| --------------------------------------------------------------------------------------------------------------- | --------- | -------------------------------------------------------------------------------------- |
| `__constructor(admin, token_wasm_hash, distributor_wasm_hash)`                                                  | deployer  | stores the admin and the uploaded wasm hashes of both child contracts                  |
| `create_property(property_id, name, symbol, max_supply, payout_token, claim_window_secs)`                       | admin     | deploys both child contracts and returns `(token_address, distributor_address)`        |
| `set_wasm_hashes(token_wasm_hash, distributor_wasm_hash)`                                                       | admin     | used for properties created afterwards; existing ones are unaffected                   |
| `propose_admin(new_admin)` / `accept_admin()` / `cancel_admin_proposal()`                                       | admin / new admin / admin | two-step admin transfer                                                |
| `upgrade(new_wasm_hash)`                                                                                        | admin     | in-place wasm upgrade of the factory                                                   |
| `get_property(property_id)`                                                                                     | none      | returns `Option<PropertyEntry>`                                                        |
| `list_properties(start, limit)`                                                                                 | none      | paginated registry view, `limit` at most `MAX_PAGE_SIZE` (50)                          |
| `admin`, `pending_admin`, `token_wasm_hash`, `distributor_wasm_hash`, `property_count`                          | none      | views                                                                                  |
| `version`                                                                                                       | none      | contract version constant                                                              |

`create_property` derives each child's deployer salt from `sha256(xdr(property_id) || suffix)`, so addresses are deterministic and creating the same `property_id` twice fails with `PropertyExists`. The token is deployed with `__constructor(admin, property_id, name, symbol, max_supply)` and the distributor with `__constructor(admin, payout_token, token_address, claim_window_secs)`; both child contracts use the factory admin as their admin. Changing the factory admin later does not change the admin of properties already created.

### Registry entry

```rust
pub struct PropertyEntry {
    pub property_id: String,
    pub token: Address,        // property-token contract
    pub distributor: Address,  // yield-distributor contract
    pub name: String,
    pub symbol: String,
    pub max_supply: i128,
    pub payout_token: Address,
}
```

`list_properties(start, limit)` returns up to `limit` entries starting at index `start` (0-based, in creation order); an out-of-range `start` returns an empty vector. Each property's id is stored under its own `PropertyIdAt(index)` key, so the cost of creating or listing a property does not grow with the size of the registry.

### Events

`PropertyCreated { property_id (topic), token, distributor }`, `WasmHashesUpdated`, `AdminProposed`, `AdminChanged`, `AdminProposalCancelled`, `Upgraded`.

Errors (code): `PropertyExists` (1), `InvalidAmount` (2), `InvalidLimit` (3), `InvalidMetadata` (4), `NoPendingAdmin` (5).

## Build, test, deploy

```bash
cargo build --target wasm32v1-none --release   # first: tests load the built wasm
cargo test
cargo clippy --all-targets -- -D warnings

# with a funded identity:
stellar keys generate --global admin --network testnet --fund
scripts/deploy-contracts.sh admin <property-uuid> "Lekki Garden Shares" LKGS 10000 <usdc-sac-id> testnet [claim-window-secs]
```

`scripts/deploy-contracts.sh` uploads the `property_token.wasm` and `yield_distributor.wasm` hashes and deploys the `property-factory` with those hashes (or, if `deployments/<network>.json` already names a factory, points it at the new hashes with `set_wasm_hashes`). It then calls `create_property` and prints the factory ID plus the token and distributor addresses returned by the call. The claim window defaults to one year.

Then record the IDs in `deployments/testnet.json` and copy them into `src/shared/contracts/contracts.testnet.json` in both [defi-estate-frontend](https://github.com/defi-estate/defi-estate-frontend) and [defi-estate-backend](https://github.com/defi-estate/defi-estate-backend).

## Upgrading a deployed contract

All three contracts expose an admin-gated `upgrade(new_wasm_hash)` that calls `update_current_contract_wasm`, so a bug fix ships without migrating holders to a new contract ID. Storage (balances, whitelist, allocations, claims) is preserved.

1. Build the new wasm:

   ```bash
   stellar contract build            # targets wasm32v1-none
   ```

2. Upload the wasm and note the returned hash:

   ```bash
   stellar contract upload \
     --wasm target/wasm32v1-none/release/property_token.wasm \
     --source admin --network testnet
   ```

3. Invoke `upgrade` on the deployed contract with that hash (repeat for `yield_distributor.wasm` / the distributor ID):

   ```bash
   stellar contract invoke \
     --id <contract-id> \
     --source admin --network testnet \
     -- upgrade --new_wasm_hash <wasm-hash>
   ```

4. Verify the new code is live:

   ```bash
   stellar contract invoke --id <contract-id> --network testnet -- version
   ```

Notes:

- Only the contract admin can upgrade; the call fails auth otherwise.
- An `Upgraded` event carrying the new wasm hash is emitted on success.
- The new wasm must keep the existing storage layout and exported interface, or existing state becomes unreadable.
- Test the upgrade on testnet before mainnet, and record the new wasm hash alongside the contract IDs in `deployments/testnet.json`.
