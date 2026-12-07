//! Property-based tests for the yield-distributor contract.
//!
//! Random sequences of `distribute`, `claim` and `reclaim` calls are run
//! against the real contract, a property token and a Stellar Asset Contract,
//! and after every step the accounting invariant must hold:
//!
//! ```text
//! payout balance held == total_distributed - total_claimed - total_reclaimed
//!                     == sum of claimable(holder)
//! ```
//!
//! Case counts and sequence lengths are kept modest so the suite finishes
//! quickly in CI. On failure, proptest shrinks the input to a minimal
//! reproducing sequence and prints it.

extern crate std;

use property_token::{PropertyToken, PropertyTokenClient};
use proptest::prelude::*;
use soroban_sdk::testutils::{Address as _, Ledger as _};
use soroban_sdk::token::{StellarAssetClient, TokenClient};
use soroban_sdk::{Address, Env, Map, String};
use std::vec::Vec;

use crate::{YieldDistributor, YieldDistributorClient};

const NUM_HOLDERS: usize = 4;
const CLAIM_WINDOW_SECS: u64 = 1_000;

#[derive(Clone, Debug)]
enum Op {
    /// Credit `amounts[i]` to holder `i`; zero amounts are left out.
    Distribute {
        amounts: [i128; NUM_HOLDERS],
    },
    Claim {
        holder: usize,
    },
    /// Let the claim window lapse, then reclaim `holder`'s balance.
    Reclaim {
        holder: usize,
    },
}

fn op_strategy() -> impl Strategy<Value = Op> {
    prop_oneof![
        prop::array::uniform4(0i128..=1_000).prop_map(|amounts| Op::Distribute { amounts }),
        (0..NUM_HOLDERS).prop_map(|holder| Op::Claim { holder }),
        (0..NUM_HOLDERS).prop_map(|holder| Op::Reclaim { holder }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 48,
        max_shrink_iters: 2_000,
        ..ProptestConfig::default()
    })]

    #[test]
    fn payout_balance_matches_accounting(ops in prop::collection::vec(op_strategy(), 0..=16)) {
        let env = Env::default();
        env.mock_all_auths();
        env.cost_estimate().budget().reset_unlimited();
        let admin = Address::generate(&env);

        let sac = env.register_stellar_asset_contract_v2(admin.clone());
        StellarAssetClient::new(&env, &sac.address()).mint(&admin, &i128::from(u32::MAX));
        let usdc = TokenClient::new(&env, &sac.address());

        let share_token_id = env.register(
            PropertyToken,
            (
                admin.clone(),
                String::from_str(&env, "prop-proptest"),
                String::from_str(&env, "Proptest Shares"),
                String::from_str(&env, "PPT"),
                1_000i128,
            ),
        );
        let share_token = PropertyTokenClient::new(&env, &share_token_id);
        let id = env.register(
            YieldDistributor,
            (admin.clone(), sac.address(), share_token_id, CLAIM_WINDOW_SECS),
        );
        let client = YieldDistributorClient::new(&env, &id);

        let holders: Vec<Address> = (0..NUM_HOLDERS)
            .map(|_| {
                let a = Address::generate(&env);
                share_token.set_whitelisted(&a, &true);
                a
            })
            .collect();

        for op in &ops {
            match op {
                Op::Distribute { amounts } => {
                    let mut allocations = Map::new(&env);
                    for (holder, amount) in holders.iter().zip(amounts.iter()) {
                        if *amount > 0 {
                            allocations.set(holder.clone(), *amount);
                        }
                    }
                    // An all-zero draw is rejected; the invariant must still hold.
                    let _ = client.try_distribute(&allocations);
                }
                Op::Claim { holder } => {
                    let _ = client.try_claim(&holders[*holder]);
                }
                Op::Reclaim { holder } => {
                    let now = env.ledger().timestamp();
                    env.ledger().set_timestamp(now + CLAIM_WINDOW_SECS);
                    let _ = client.try_reclaim(&holders[*holder]);
                }
            }

            let held = usdc.balance(&client.address);
            let owed: i128 = holders.iter().map(|h| client.claimable(h)).sum();
            prop_assert_eq!(
                held,
                client.total_distributed() - client.total_claimed() - client.total_reclaimed()
            );
            prop_assert_eq!(held, owed);
        }
    }
}
