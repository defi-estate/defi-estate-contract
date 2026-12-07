use soroban_sdk::{contracttype, Address, BytesN, Env, String};

/// About 30 days at 5 second ledgers, matching the child contracts.
const TTL_EXTEND_TO: u32 = 518_400;
const TTL_THRESHOLD: u32 = TTL_EXTEND_TO - 17_280;

/// Storage keys for the property factory.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DataKey {
    /// The factory admin (instance storage).
    Admin,
    /// Proposed successor admin, until accepted (instance storage).
    PendingAdmin,
    /// Uploaded wasm hash of the property-token contract (instance storage).
    TokenWasmHash,
    /// Uploaded wasm hash of the yield-distributor contract (instance storage).
    DistributorWasmHash,
    /// Number of properties created (instance storage).
    PropertyCount,
    /// Registry entry for a property id (persistent storage).
    Property(String),
    /// Property id at a creation-order index (persistent storage).
    PropertyIdAt(u32),
}

/// A registry entry describing one property and its deployed contracts.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PropertyEntry {
    pub property_id: String,
    /// The `property-token` contract.
    pub token: Address,
    /// The `yield-distributor` contract.
    pub distributor: Address,
    pub name: String,
    pub symbol: String,
    pub max_supply: i128,
    pub payout_token: Address,
}

pub fn extend_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
}

fn extend_persistent(env: &Env, key: &DataKey) {
    env.storage()
        .persistent()
        .extend_ttl(key, TTL_THRESHOLD, TTL_EXTEND_TO);
}

// Admin

pub fn admin(env: &Env) -> Address {
    env.storage().instance().get(&DataKey::Admin).unwrap()
}

pub fn set_admin(env: &Env, admin: &Address) {
    env.storage().instance().set(&DataKey::Admin, admin);
}

pub fn pending_admin(env: &Env) -> Option<Address> {
    env.storage().instance().get(&DataKey::PendingAdmin)
}

pub fn set_pending_admin(env: &Env, admin: &Address) {
    env.storage().instance().set(&DataKey::PendingAdmin, admin);
}

pub fn clear_pending_admin(env: &Env) {
    env.storage().instance().remove(&DataKey::PendingAdmin);
}

// Wasm hashes

pub fn token_wasm_hash(env: &Env) -> BytesN<32> {
    env.storage()
        .instance()
        .get(&DataKey::TokenWasmHash)
        .unwrap()
}

pub fn set_token_wasm_hash(env: &Env, hash: &BytesN<32>) {
    env.storage().instance().set(&DataKey::TokenWasmHash, hash);
}

pub fn distributor_wasm_hash(env: &Env) -> BytesN<32> {
    env.storage()
        .instance()
        .get(&DataKey::DistributorWasmHash)
        .unwrap()
}

pub fn set_distributor_wasm_hash(env: &Env, hash: &BytesN<32>) {
    env.storage()
        .instance()
        .set(&DataKey::DistributorWasmHash, hash);
}

// Registry

pub fn property_count(env: &Env) -> u32 {
    env.storage()
        .instance()
        .get(&DataKey::PropertyCount)
        .unwrap_or(0)
}

pub fn set_property_count(env: &Env, count: u32) {
    env.storage()
        .instance()
        .set(&DataKey::PropertyCount, &count);
}

pub fn has_property(env: &Env, property_id: &String) -> bool {
    env.storage()
        .persistent()
        .has(&DataKey::Property(property_id.clone()))
}

pub fn property(env: &Env, property_id: &String) -> Option<PropertyEntry> {
    let key = DataKey::Property(property_id.clone());
    let entry: Option<PropertyEntry> = env.storage().persistent().get(&key);
    if entry.is_some() {
        extend_persistent(env, &key);
    }
    entry
}

pub fn set_property(env: &Env, entry: &PropertyEntry) {
    let key = DataKey::Property(entry.property_id.clone());
    env.storage().persistent().set(&key, entry);
    extend_persistent(env, &key);
}

pub fn property_id_at(env: &Env, index: u32) -> Option<String> {
    let key = DataKey::PropertyIdAt(index);
    let id: Option<String> = env.storage().persistent().get(&key);
    if id.is_some() {
        extend_persistent(env, &key);
    }
    id
}

pub fn set_property_id_at(env: &Env, index: u32, property_id: &String) {
    let key = DataKey::PropertyIdAt(index);
    env.storage().persistent().set(&key, property_id);
    extend_persistent(env, &key);
}
