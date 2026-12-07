//! Minimal client for the parts of `property-token` the distributor calls.
//!
//! The generic SEP-41 `token::Client` does not expose the whitelist, so the
//! distributor declares only the function it needs instead of depending on
//! the `property-token` crate at build time.

use soroban_sdk::{contractclient, Address, Env};

#[allow(dead_code)]
#[contractclient(name = "ShareTokenClient")]
pub trait ShareToken {
    /// Whether `account` has passed KYC and may hold shares.
    fn is_whitelisted(env: Env, account: Address) -> bool;
}
