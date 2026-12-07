use soroban_sdk::{contractevent, Address, BytesN, Env, String};

/// Emitted when the factory deploys and registers a new property.
#[contractevent]
pub struct PropertyCreated {
    #[topic]
    pub property_id: String,
    pub token: Address,
    pub distributor: Address,
}

/// Emitted when the admin replaces the child-contract wasm hashes.
#[contractevent]
pub struct WasmHashesUpdated {
    pub token_wasm_hash: BytesN<32>,
    pub distributor_wasm_hash: BytesN<32>,
}

#[contractevent]
pub struct AdminProposed {
    #[topic]
    pub new_admin: Address,
}

#[contractevent]
pub struct AdminChanged {
    #[topic]
    pub new_admin: Address,
}

#[contractevent]
pub struct AdminProposalCancelled {}

#[contractevent]
pub struct Upgraded {
    pub new_wasm_hash: BytesN<32>,
}

pub fn property_created(env: &Env, property_id: String, token: Address, distributor: Address) {
    PropertyCreated {
        property_id,
        token,
        distributor,
    }
    .publish(env);
}

pub fn wasm_hashes_updated(
    env: &Env,
    token_wasm_hash: BytesN<32>,
    distributor_wasm_hash: BytesN<32>,
) {
    WasmHashesUpdated {
        token_wasm_hash,
        distributor_wasm_hash,
    }
    .publish(env);
}

pub fn admin_proposed(env: &Env, new_admin: Address) {
    AdminProposed { new_admin }.publish(env);
}

pub fn admin_changed(env: &Env, new_admin: Address) {
    AdminChanged { new_admin }.publish(env);
}

pub fn admin_proposal_cancelled(env: &Env) {
    AdminProposalCancelled {}.publish(env);
}

pub fn upgraded(env: &Env, new_wasm_hash: BytesN<32>) {
    Upgraded { new_wasm_hash }.publish(env);
}
