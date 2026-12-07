//! Property factory.
//!
//! Deploys one `property-token` and one `yield-distributor` per property in a
//! single admin call, wires the distributor to the token, and keeps an
//! on-chain registry of every property it created.
#![no_std]

mod errors;
mod events;
mod storage;

#[cfg(test)]
mod test;

pub use errors::Error;
pub use storage::PropertyEntry;

use soroban_sdk::{
    contract, contractimpl, panic_with_error, xdr::ToXdr, Address, Bytes, BytesN, Env, String,
    Vec,
};

/// Contract version, bumped on every upgrade.
pub const VERSION: u32 = 1;

/// Maximum number of entries `list_properties` returns per call.
pub const MAX_PAGE_SIZE: u32 = 50;

/// Salt suffixes that keep the token and distributor addresses distinct.
const TOKEN_SALT: u8 = 0;
const DISTRIBUTOR_SALT: u8 = 1;

#[contract]
pub struct PropertyFactory;

#[contractimpl]
impl PropertyFactory {
    /// Stores the admin and the uploaded wasm hashes of the
    /// `property-token` and `yield-distributor` contracts.
    pub fn __constructor(
        env: Env,
        admin: Address,
        token_wasm_hash: BytesN<32>,
        distributor_wasm_hash: BytesN<32>,
    ) {
        storage::set_admin(&env, &admin);
        storage::set_token_wasm_hash(&env, &token_wasm_hash);
        storage::set_distributor_wasm_hash(&env, &distributor_wasm_hash);
        storage::set_property_count(&env, 0);
        storage::extend_instance(&env);
    }

    /// Deploys a `property-token` and a `yield-distributor` for a property and
    /// registers them. Both child contracts use the factory admin as their
    /// admin. Returns `(token_address, distributor_address)`. Admin only.
    pub fn create_property(
        env: Env,
        property_id: String,
        name: String,
        symbol: String,
        max_supply: i128,
        payout_token: Address,
        claim_window_secs: u64,
    ) -> (Address, Address) {
        let admin = storage::admin(&env);
        admin.require_auth();

        if property_id.is_empty() || name.is_empty() || symbol.is_empty() {
            panic_with_error!(&env, Error::InvalidMetadata);
        }
        if max_supply <= 0 {
            panic_with_error!(&env, Error::InvalidAmount);
        }
        if storage::has_property(&env, &property_id) {
            panic_with_error!(&env, Error::PropertyExists);
        }

        let token = env
            .deployer()
            .with_current_contract(derive_salt(&env, &property_id, TOKEN_SALT))
            .deploy_v2(
                storage::token_wasm_hash(&env),
                (
                    admin.clone(),
                    property_id.clone(),
                    name.clone(),
                    symbol.clone(),
                    max_supply,
                ),
            );
        let distributor = env
            .deployer()
            .with_current_contract(derive_salt(&env, &property_id, DISTRIBUTOR_SALT))
            .deploy_v2(
                storage::distributor_wasm_hash(&env),
                (
                    admin,
                    payout_token.clone(),
                    token.clone(),
                    claim_window_secs,
                ),
            );

        storage::set_property(
            &env,
            &PropertyEntry {
                property_id: property_id.clone(),
                token: token.clone(),
                distributor: distributor.clone(),
                name,
                symbol,
                max_supply,
                payout_token,
            },
        );
        let index = storage::property_count(&env);
        storage::set_property_id_at(&env, index, &property_id);
        storage::set_property_count(&env, index + 1);
        storage::extend_instance(&env);

        events::property_created(&env, property_id, token.clone(), distributor.clone());
        (token, distributor)
    }

    /// Replaces the wasm hashes used for properties created from now on.
    /// Already deployed properties are unaffected. Admin only.
    pub fn set_wasm_hashes(
        env: Env,
        token_wasm_hash: BytesN<32>,
        distributor_wasm_hash: BytesN<32>,
    ) {
        storage::admin(&env).require_auth();
        storage::set_token_wasm_hash(&env, &token_wasm_hash);
        storage::set_distributor_wasm_hash(&env, &distributor_wasm_hash);
        storage::extend_instance(&env);
        events::wasm_hashes_updated(&env, token_wasm_hash, distributor_wasm_hash);
    }

    /// Proposes `new_admin` as the successor. Admin only.
    pub fn propose_admin(env: Env, new_admin: Address) {
        storage::admin(&env).require_auth();
        storage::set_pending_admin(&env, &new_admin);
        events::admin_proposed(&env, new_admin);
    }

    /// Completes the transfer. Must be signed by the proposed admin.
    pub fn accept_admin(env: Env) {
        let new_admin = storage::pending_admin(&env)
            .unwrap_or_else(|| panic_with_error!(&env, Error::NoPendingAdmin));
        new_admin.require_auth();
        storage::set_admin(&env, &new_admin);
        storage::clear_pending_admin(&env);
        events::admin_changed(&env, new_admin);
    }

    /// Clears a pending proposal. Admin only.
    pub fn cancel_admin_proposal(env: Env) {
        storage::admin(&env).require_auth();
        storage::clear_pending_admin(&env);
        events::admin_proposal_cancelled(&env);
    }

    /// Replaces the factory code in place. Admin only.
    pub fn upgrade(env: Env, new_wasm_hash: BytesN<32>) {
        storage::admin(&env).require_auth();
        env.deployer()
            .update_current_contract_wasm(new_wasm_hash.clone());
        events::upgraded(&env, new_wasm_hash);
    }

    // Views

    /// The registry entry for `property_id`, if it was created here.
    pub fn get_property(env: Env, property_id: String) -> Option<PropertyEntry> {
        storage::property(&env, &property_id)
    }

    /// Registry entries in creation order, from index `start`, at most
    /// `limit` of them. `limit` must not exceed `MAX_PAGE_SIZE`.
    pub fn list_properties(env: Env, start: u32, limit: u32) -> Vec<PropertyEntry> {
        if limit > MAX_PAGE_SIZE {
            panic_with_error!(&env, Error::InvalidLimit);
        }
        let count = storage::property_count(&env);
        let end = start.saturating_add(limit).min(count);
        let mut result = Vec::new(&env);
        for i in start..end {
            if let Some(entry) =
                storage::property_id_at(&env, i).and_then(|id| storage::property(&env, &id))
            {
                result.push_back(entry);
            }
        }
        result
    }

    pub fn property_count(env: Env) -> u32 {
        storage::property_count(&env)
    }

    pub fn token_wasm_hash(env: Env) -> BytesN<32> {
        storage::token_wasm_hash(&env)
    }

    pub fn distributor_wasm_hash(env: Env) -> BytesN<32> {
        storage::distributor_wasm_hash(&env)
    }

    pub fn admin(env: Env) -> Address {
        storage::admin(&env)
    }

    pub fn pending_admin(env: Env) -> Option<Address> {
        storage::pending_admin(&env)
    }

    pub fn version(_env: Env) -> u32 {
        VERSION
    }
}

/// Deterministic deployer salt: `sha256(xdr(property_id) || suffix)`.
fn derive_salt(env: &Env, property_id: &String, suffix: u8) -> BytesN<32> {
    let mut bytes = Bytes::new(env);
    bytes.append(&property_id.clone().to_xdr(env));
    bytes.push_back(suffix);
    env.crypto().sha256(&bytes).into()
}
