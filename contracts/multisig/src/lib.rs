//! M-of-N multi-signature wallet contract.
//!
//! Any signer can propose a transfer. Once M signers approve,
//! any signer can execute it. Executed proposals are immutable.

#![no_std]

use soroban_sdk::{contract, contractimpl, panic_with_error, Address, Env, Vec};

mod errors;
mod events;
mod storage;
mod token_client;
mod types;

pub use errors::MultisigError;
pub use types::Proposal;

use token_client::TokenClient;

#[contract]
pub struct MultisigContract;

#[contractimpl]
impl MultisigContract {
    /// Initialize with a list of signers and a threshold.
    pub fn initialize(env: Env, signers: Vec<Address>, threshold: u32) {
        if storage::is_initialized(&env) {
            panic_with_error!(&env, MultisigError::AlreadyInitialized);
        }
        if threshold == 0 || threshold as usize > signers.len() as usize {
            panic_with_error!(&env, MultisigError::InvalidThreshold);
        }
        // count_approvals() sums one approval per entry in the signers
        // list, not per unique address — a duplicate would let that one
        // signer's approval count twice toward the threshold.
        for i in 0..signers.len() {
            for j in (i + 1)..signers.len() {
                if signers.get(i).unwrap() == signers.get(j).unwrap() {
                    panic_with_error!(&env, MultisigError::DuplicateSigner);
                }
            }
        }
        storage::set_signers(&env, &signers);
        storage::set_threshold(&env, threshold);
        storage::set_proposal_count(&env, 0);
    }

    /// Propose a token transfer. Any signer can propose.
    /// Returns the proposal ID.
    pub fn propose(env: Env, proposer: Address, to: Address, amount: i128, token: Address) -> u32 {
        proposer.require_auth();
        storage::require_signer(&env, &proposer);

        if amount <= 0 {
            panic_with_error!(&env, MultisigError::InvalidAmount);
        }

        let id = storage::get_proposal_count(&env);
        let proposal = Proposal {
            to: to.clone(),
            amount,
            token: token.clone(),
            executed: false,
        };
        storage::set_proposal(&env, id, &proposal);
        storage::set_proposal_count(&env, id + 1);
        events::emit_proposed(&env, id, &proposer, &to, amount);
        id
    }

    /// Approve a proposal. Each signer can approve once.
    pub fn approve(env: Env, signer: Address, proposal_id: u32) {
        signer.require_auth();
        storage::require_signer(&env, &signer);

        let proposal = storage::get_proposal(&env, proposal_id);
        if proposal.executed {
            panic_with_error!(&env, MultisigError::AlreadyExecuted);
        }
        storage::set_approval(&env, proposal_id, &signer, true);
        events::emit_approved(&env, proposal_id, &signer);
    }

    /// Execute a proposal once threshold approvals are met.
    pub fn execute(env: Env, executor: Address, proposal_id: u32) {
        executor.require_auth();
        storage::require_signer(&env, &executor);

        let mut proposal = storage::get_proposal(&env, proposal_id);
        if proposal.executed {
            panic_with_error!(&env, MultisigError::AlreadyExecuted);
        }

        let approval_count = storage::count_approvals(&env, proposal_id);
        let threshold = storage::get_threshold(&env);
        if approval_count < threshold {
            panic_with_error!(&env, MultisigError::InsufficientApprovals);
        }

        proposal.executed = true;
        storage::set_proposal(&env, proposal_id, &proposal);

        let token = TokenClient::new(&env, &proposal.token);
        token.transfer(
            &env.current_contract_address(),
            &proposal.to,
            &proposal.amount,
        );

        events::emit_executed(&env, proposal_id, &executor);
    }

    /// Return approval count for a proposal.
    pub fn approval_count(env: Env, proposal_id: u32) -> u32 {
        storage::count_approvals(&env, proposal_id)
    }

    /// Return the configured threshold.
    pub fn threshold(env: Env) -> u32 {
        storage::get_threshold(&env)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::{
        testutils::storage::Instance as _, testutils::storage::Persistent as _,
        testutils::Address as _, testutils::Ledger as _, Env, Vec,
    };

    #[test]
    fn test_initialize_extends_the_instance_ttl() {
        // Same class of gap already fixed in oracle/access-control/token:
        // Signers/Threshold/Count live in instance storage. Losing the
        // instance to archival would make every function inoperable
        // (require_signer reads Signers on every proposal/approval/
        // execution), not just one proposal.
        let env = Env::default();
        env.mock_all_auths();
        let (_signers, contract_id) = setup(&env, 3, 2);

        let (ttl, max_ttl) = env.as_contract(&contract_id, || {
            (env.storage().instance().get_ttl(), env.storage().max_ttl())
        });
        assert!(
            ttl > max_ttl / 2,
            "expected initialize to extend the instance TTL close to max_ttl ({max_ttl}), got {ttl}"
        );
    }

    #[test]
    fn test_propose_refreshes_the_instance_ttl_of_an_aging_contract() {
        let env = Env::default();
        env.mock_all_auths();
        let (signers, contract_id) = setup(&env, 3, 2);
        let client = MultisigContractClient::new(&env, &contract_id);

        let initial_ttl = env.as_contract(&contract_id, || env.storage().instance().get_ttl());

        env.ledger()
            .set_sequence_number(env.ledger().sequence() + initial_ttl / 2);

        let ttl_before_write = env.as_contract(&contract_id, || env.storage().instance().get_ttl());
        assert!(
            ttl_before_write < initial_ttl,
            "sanity check: instance TTL should have visibly decreased after advancing the ledger"
        );

        let token = Address::generate(&env);
        let recipient = Address::generate(&env);
        client.propose(&signers.get(0).unwrap(), &recipient, &1_000_000, &token);

        let ttl_after_write = env.as_contract(&contract_id, || env.storage().instance().get_ttl());
        assert!(
            ttl_after_write > ttl_before_write,
            "propose() (which reads Signers via require_signer) should refresh the instance TTL too"
        );
    }

    fn setup(env: &Env, n: u32, threshold: u32) -> (Vec<Address>, Address) {
        let contract_id = env.register(MultisigContract, ());
        let mut signers = Vec::new(env);
        for _ in 0..n {
            signers.push_back(Address::generate(env));
        }
        let client = MultisigContractClient::new(env, &contract_id);
        client.initialize(&signers, &threshold);
        (signers, contract_id)
    }

    #[test]
    fn test_propose_extends_the_persistent_entry_ttl() {
        // Same class of gap fixed in oracle/access-control/dao-voting/
        // escrow: a proposal entry that never has its TTL extended
        // eventually gets archived from disuse, even though nothing about
        // it changed.
        let env = Env::default();
        env.mock_all_auths();
        let (signers, contract_id) = setup(&env, 3, 2);
        let client = MultisigContractClient::new(&env, &contract_id);

        let token = Address::generate(&env);
        let recipient = Address::generate(&env);
        let id = client.propose(&signers.get(0).unwrap(), &recipient, &1_000_000, &token);

        let (ttl, max_ttl) = env.as_contract(&contract_id, || {
            (
                env.storage()
                    .persistent()
                    .get_ttl(&(soroban_sdk::Symbol::new(&env, "P"), id)),
                env.storage().max_ttl(),
            )
        });
        assert!(
            ttl > max_ttl / 2,
            "expected propose() to extend the TTL close to max_ttl ({max_ttl}), got {ttl}"
        );
    }

    #[test]
    fn test_approve_extends_the_persistent_approval_ttl() {
        let env = Env::default();
        env.mock_all_auths();
        let (signers, contract_id) = setup(&env, 3, 2);
        let client = MultisigContractClient::new(&env, &contract_id);

        let token = Address::generate(&env);
        let recipient = Address::generate(&env);
        let id = client.propose(&signers.get(0).unwrap(), &recipient, &1_000_000, &token);
        client.approve(&signers.get(0).unwrap(), &id);

        let key = (
            soroban_sdk::Symbol::new(&env, "A"),
            id,
            signers.get(0).unwrap(),
        );
        let (ttl, max_ttl) = env.as_contract(&contract_id, || {
            (
                env.storage().persistent().get_ttl(&key),
                env.storage().max_ttl(),
            )
        });
        assert!(
            ttl > max_ttl / 2,
            "expected approve() to extend the approval's TTL close to max_ttl ({max_ttl}), got {ttl}"
        );
    }

    #[test]
    fn test_count_approvals_refreshes_the_ttl_of_an_aging_approval() {
        let env = Env::default();
        env.mock_all_auths();
        let (signers, contract_id) = setup(&env, 3, 2);
        let client = MultisigContractClient::new(&env, &contract_id);

        let token = Address::generate(&env);
        let recipient = Address::generate(&env);
        let id = client.propose(&signers.get(0).unwrap(), &recipient, &1_000_000, &token);
        client.approve(&signers.get(0).unwrap(), &id);

        let key = (
            soroban_sdk::Symbol::new(&env, "A"),
            id,
            signers.get(0).unwrap(),
        );
        let initial_ttl =
            env.as_contract(&contract_id, || env.storage().persistent().get_ttl(&key));

        env.ledger()
            .set_sequence_number(env.ledger().sequence() + initial_ttl / 2);

        let ttl_before_read =
            env.as_contract(&contract_id, || env.storage().persistent().get_ttl(&key));
        assert!(
            ttl_before_read < initial_ttl,
            "sanity check: TTL should have visibly decreased after advancing the ledger"
        );

        client.approval_count(&id);

        let ttl_after_read =
            env.as_contract(&contract_id, || env.storage().persistent().get_ttl(&key));
        assert!(
            ttl_after_read > ttl_before_read,
            "approval_count() should refresh an existing approval's TTL on read, not just on write"
        );
    }

    #[test]
    fn test_initialize() {
        let env = Env::default();
        env.mock_all_auths();
        let (_, contract_id) = setup(&env, 3, 2);
        let client = MultisigContractClient::new(&env, &contract_id);
        assert_eq!(client.threshold(), 2);
    }

    #[test]
    fn test_execute_transfers_real_token_balance() {
        use soroban_sdk::String;
        use soroban_token::{TokenContract, TokenContractClient};

        let env = Env::default();
        env.mock_all_auths();

        let (signers, contract_id) = setup(&env, 3, 2);
        let client = MultisigContractClient::new(&env, &contract_id);

        let token_admin = Address::generate(&env);
        let token_id = env.register(TokenContract, ());
        let token_client = TokenContractClient::new(&env, &token_id);
        token_client.initialize(
            &token_admin,
            &String::from_str(&env, "DevKit Token"),
            &String::from_str(&env, "DKT"),
            &7,
            &false,
        );
        token_client.mint(&contract_id, &1_000_000);

        let recipient = Address::generate(&env);
        let proposal_id = client.propose(&signers.get(0).unwrap(), &recipient, &400_000, &token_id);
        client.approve(&signers.get(0).unwrap(), &proposal_id);
        client.approve(&signers.get(1).unwrap(), &proposal_id);

        client.execute(&signers.get(0).unwrap(), &proposal_id);

        assert_eq!(token_client.balance(&recipient), 400_000);
        assert_eq!(token_client.balance(&contract_id), 600_000);
    }

    #[test]
    #[should_panic(expected = "Error(Contract, #5)")]
    fn test_execute_twice_panics() {
        use soroban_sdk::String;
        use soroban_token::{TokenContract, TokenContractClient};

        let env = Env::default();
        env.mock_all_auths();

        let (signers, contract_id) = setup(&env, 3, 2);
        let client = MultisigContractClient::new(&env, &contract_id);

        let token_admin = Address::generate(&env);
        let token_id = env.register(TokenContract, ());
        let token_client = TokenContractClient::new(&env, &token_id);
        token_client.initialize(
            &token_admin,
            &String::from_str(&env, "DevKit Token"),
            &String::from_str(&env, "DKT"),
            &7,
            &false,
        );
        token_client.mint(&contract_id, &1_000_000);

        let recipient = Address::generate(&env);
        let proposal_id = client.propose(&signers.get(0).unwrap(), &recipient, &400_000, &token_id);
        client.approve(&signers.get(0).unwrap(), &proposal_id);
        client.approve(&signers.get(1).unwrap(), &proposal_id);

        client.execute(&signers.get(0).unwrap(), &proposal_id);
        client.execute(&signers.get(0).unwrap(), &proposal_id);
    }

    #[test]
    #[should_panic(expected = "Error(Contract, #7)")]
    fn test_initialize_rejects_duplicate_signers() {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register(MultisigContract, ());
        let client = MultisigContractClient::new(&env, &contract_id);

        let a = Address::generate(&env);
        let b = Address::generate(&env);
        let mut signers = Vec::new(&env);
        signers.push_back(a.clone());
        signers.push_back(b);
        signers.push_back(a); // duplicate — would let `a` alone satisfy a
                              // threshold of 2 by "approving" once, since
                              // count_approvals iterates signers, not a set.
        client.initialize(&signers, &2);
    }

    #[test]
    #[should_panic(expected = "Error(Contract, #8)")]
    fn test_propose_rejects_negative_amount() {
        let env = Env::default();
        env.mock_all_auths();
        let (signers, contract_id) = setup(&env, 3, 2);
        let client = MultisigContractClient::new(&env, &contract_id);

        let token = Address::generate(&env);
        let recipient = Address::generate(&env);

        // execute() calls token.transfer(contract, to, proposal.amount) on
        // whatever token the proposer named — TokenInterface works against
        // any SEP-41-shaped token, not just this repo's own (which now
        // rejects non-positive amounts itself). A malicious/buggy proposer
        // shouldn't be able to get a negative-amount proposal past M
        // signers' approval in the first place.
        client.propose(&signers.get(0).unwrap(), &recipient, &-1_000, &token);
    }

    #[test]
    fn test_propose_and_approve() {
        let env = Env::default();
        env.mock_all_auths();
        let (signers, contract_id) = setup(&env, 3, 2);
        let client = MultisigContractClient::new(&env, &contract_id);

        let token = Address::generate(&env);
        let recipient = Address::generate(&env);
        let proposal_id = client.propose(&signers.get(0).unwrap(), &recipient, &1_000_000, &token);

        client.approve(&signers.get(0).unwrap(), &proposal_id);
        assert_eq!(client.approval_count(&proposal_id), 1);

        client.approve(&signers.get(1).unwrap(), &proposal_id);
        assert_eq!(client.approval_count(&proposal_id), 2);
    }

    #[test]
    fn test_repeated_approval_from_same_signer_is_a_safe_noop() {
        let env = Env::default();
        env.mock_all_auths();
        let (signers, contract_id) = setup(&env, 3, 2);
        let client = MultisigContractClient::new(&env, &contract_id);

        let token = Address::generate(&env);
        let recipient = Address::generate(&env);
        let proposal_id = client.propose(&signers.get(0).unwrap(), &recipient, &1_000, &token);
        let signer = signers.get(0).unwrap();

        client.approve(&signer, &proposal_id);
        assert_eq!(client.approval_count(&proposal_id), 1);

        // Approval storage is keyed by (proposal, signer), so a repeated
        // approval overwrites the same true value and cannot meet threshold.
        client.approve(&signer, &proposal_id);
        assert_eq!(client.approval_count(&proposal_id), 1);
    }

    /// Realistic usage sequence: a 2-of-3 treasury funds a payout. A signer
    /// proposes, approvals are collected, an early execute is refused, and
    /// once the threshold is met a third signer executes exactly once.
    #[test]
    fn test_realistic_treasury_payout_sequence() {
        use soroban_sdk::String;
        use soroban_token::{TokenContract, TokenContractClient};

        let env = Env::default();
        env.mock_all_auths();

        // 1. Deploy a 2-of-3 wallet and fund it with tokens.
        let (signers, contract_id) = setup(&env, 3, 2);
        let client = MultisigContractClient::new(&env, &contract_id);
        let (s0, s1, s2) = (
            signers.get(0).unwrap(),
            signers.get(1).unwrap(),
            signers.get(2).unwrap(),
        );
        let token_id = env.register(TokenContract, ());
        let token_client = TokenContractClient::new(&env, &token_id);
        token_client.initialize(
            &Address::generate(&env),
            &String::from_str(&env, "DevKit Token"),
            &String::from_str(&env, "DKT"),
            &7,
            &false,
        );
        token_client.mint(&contract_id, &1_000_000);
        assert_eq!(client.threshold(), 2);

        // 2. A non-signer cannot open a proposal.
        let outsider = Address::generate(&env);
        let payee = Address::generate(&env);
        assert_eq!(
            client.try_propose(&outsider, &payee, &400_000, &token_id),
            Err(Ok(soroban_sdk::Error::from(MultisigError::NotSigner)))
        );

        // 3. A signer proposes a payout; nobody has approved yet.
        let id = client.propose(&s0, &payee, &400_000, &token_id);
        assert_eq!(client.approval_count(&id), 0);

        // 4. One approval is below the threshold, so execute is refused and
        //    no funds move.
        client.approve(&s0, &id);
        assert_eq!(client.approval_count(&id), 1);
        assert_eq!(
            client.try_execute(&s0, &id),
            Err(Ok(soroban_sdk::Error::from(
                MultisigError::InsufficientApprovals
            )))
        );
        assert_eq!(token_client.balance(&payee), 0);

        // 5. A second approval meets the threshold; the third signer, who
        //    did not approve, executes.
        client.approve(&s1, &id);
        assert_eq!(client.approval_count(&id), 2);
        client.execute(&s2, &id);
        assert_eq!(token_client.balance(&payee), 400_000);
        assert_eq!(token_client.balance(&contract_id), 600_000);

        // 6. The proposal is now immutable: no replay and no late approval.
        assert_eq!(
            client.try_execute(&s0, &id),
            Err(Ok(soroban_sdk::Error::from(MultisigError::AlreadyExecuted)))
        );
        assert_eq!(
            client.try_approve(&s2, &id),
            Err(Ok(soroban_sdk::Error::from(MultisigError::AlreadyExecuted)))
        );
        assert_eq!(token_client.balance(&payee), 400_000);
    }
}
