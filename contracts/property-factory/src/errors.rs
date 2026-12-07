use soroban_sdk::contracterror;

/// Errors returned by the property factory contract.
///
/// Discriminants are part of the contract's public ABI and must remain stable.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    /// A property with the given id already exists.
    PropertyExists = 1,
    /// `max_supply` must be positive.
    InvalidAmount = 2,
    /// `list_properties` was asked for more than `MAX_PAGE_SIZE` entries.
    InvalidLimit = 3,
    /// `property_id`, `name` or `symbol` is empty.
    InvalidMetadata = 4,
    /// `accept_admin` was called with no pending proposal.
    NoPendingAdmin = 5,
}
