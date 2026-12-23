//! Role-based access control contract that lets a super admin define arbitrary roles,
//! delegate each role's administration to another role, and grant or revoke memberships.

#![no_std]

use soroban_sdk::{contract, contractimpl, panic_with_error, Address, Env, Symbol};

mod errors;
mod events;
mod storage;

pub use errors::AccessControlError;

#[contract]
pub struct AccessControlContract;

// Soroban contract entry points must take Env and SDK types by value — that
// is the SDK's calling convention; reference parameters would change the
// exported contract interface.
#[allow(clippy::needless_pass_by_value)]
#[contractimpl]
impl AccessControlContract {
    /// Initialize with a super admin address. Can only be called once.
    /// The super admin doesn't hold every role outright (`has_role` still
    /// returns false until a role is explicitly granted) — instead,
    /// `require_role_admin` lets them bypass the admin check entirely, so
    /// they can grant or revoke any role.
    pub fn initialize(env: Env, super_admin: Address) {
        if storage::is_initialized(&env) {
            panic_with_error!(&env, AccessControlError::AlreadyInitialized);
        }
        storage::set_super_admin(&env, &super_admin);
    }

    /// Grant a role to an address. Caller must hold the admin role for that role.
    pub fn grant_role(env: Env, caller: Address, role: Symbol, to: Address) {
        caller.require_auth();
        storage::require_role_admin(&env, &caller, &role);
        storage::set_role(&env, &role, &to, true);
        events::emit_role_granted(&env, &role, &to, &caller);
    }

    /// Revoke a role from an address. Caller must hold the admin role for that role.
    pub fn revoke_role(env: Env, caller: Address, role: Symbol, from: Address) {
        caller.require_auth();
        storage::require_role_admin(&env, &caller, &role);
        storage::set_role(&env, &role, &from, false);
        events::emit_role_revoked(&env, &role, &from, &caller);
    }

    /// Check if an address holds a role. Returns true/false.
    #[must_use]
    pub fn has_role(env: Env, role: Symbol, addr: Address) -> bool {
        storage::get_role(&env, &role, &addr)
    }

    /// Return the admin role configured for `role`, or `None` if none is
    /// set. With no admin role, only the super admin can grant or revoke
    /// that role.
    #[must_use]
    pub fn role_admin(env: Env, role: Symbol) -> Option<Symbol> {
        storage::get_role_admin(&env, &role)
    }

    /// Set the admin role for a given role. Super admin only.
    pub fn set_role_admin(env: Env, caller: Address, role: Symbol, admin_role: Symbol) {
        caller.require_auth();
        let super_admin = storage::get_super_admin(&env);
        if caller != super_admin {
            panic_with_error!(&env, AccessControlError::NotSuperAdmin);
        }
        storage::set_role_admin(&env, &role, &admin_role);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soroban_sdk::{
        testutils::storage::Instance as _, testutils::storage::Persistent as _,
        testutils::Address as _, testutils::Ledger as _, Env, Symbol,
    };

    #[test]
    fn test_initialize_extends_the_instance_ttl() {
        // Same class of gap as oracle's instance TTL fix, but more severe
        // here: SuperAdmin lives in instance storage and require_role_admin
        // reads it on every grant_role/revoke_role/set_role_admin call. If
        // the instance gets archived from disuse, the whole contract goes
        // inoperable, not just one role entry.
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(AccessControlContract, ());
        let client = AccessControlContractClient::new(&env, &contract_id);
        let super_admin = Address::generate(&env);

        client.initialize(&super_admin);

        let (ttl, max_ttl) = env.as_contract(&contract_id, || {
            (env.storage().instance().get_ttl(), env.storage().max_ttl())
        });
        assert!(
            ttl > max_ttl / 2,
            "expected initialize to extend the instance TTL close to max_ttl ({max_ttl}), got {ttl}"
        );
    }

    #[test]
    fn test_grant_role_refreshes_the_instance_ttl_of_an_aging_contract() {
        // grant_role -> require_role_admin -> get_super_admin, which reads
        // instance storage. Every call that checks admin rights should
        // refresh the instance TTL, not just initialize().
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(AccessControlContract, ());
        let client = AccessControlContractClient::new(&env, &contract_id);

        let super_admin = Address::generate(&env);
        let user = Address::generate(&env);
        let role = Symbol::new(&env, "minter");
        client.initialize(&super_admin);

        let initial_ttl = env.as_contract(&contract_id, || env.storage().instance().get_ttl());

        env.ledger()
            .set_sequence_number(env.ledger().sequence() + initial_ttl / 2);

        let ttl_before_write = env.as_contract(&contract_id, || env.storage().instance().get_ttl());
        assert!(
            ttl_before_write < initial_ttl,
            "sanity check: instance TTL should have visibly decreased after advancing the ledger"
        );

        client.grant_role(&super_admin, &role, &user);

        let ttl_after_write = env.as_contract(&contract_id, || env.storage().instance().get_ttl());
        assert!(
            ttl_after_write > ttl_before_write,
            "grant_role() (which reads the super admin via require_role_admin) should refresh the instance TTL too"
        );
    }

    #[test]
    fn test_grant_role_extends_the_persistent_entry_ttl() {
        // Same class of gap fixed in oracle: a role-membership entry that
        // never has its TTL extended eventually gets archived from
        // disuse, even though nothing about the role assignment changed.
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register(AccessControlContract, ());
        let client = AccessControlContractClient::new(&env, &contract_id);

        let super_admin = Address::generate(&env);
        let user = Address::generate(&env);
        let role = Symbol::new(&env, "minter");

        client.initialize(&super_admin);
        client.grant_role(&super_admin, &role, &user);

        let (ttl, max_ttl) = env.as_contract(&contract_id, || {
            (
                env.storage()
                    .persistent()
                    .get_ttl(&(role.clone(), user.clone())),
                env.storage().max_ttl(),
            )
        });
        assert!(
            ttl > max_ttl / 2,
            "expected grant_role to extend the TTL close to max_ttl ({max_ttl}), got {ttl}"
        );
    }

    #[test]
    fn test_has_role_refreshes_the_ttl_of_an_aging_entry() {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register(AccessControlContract, ());
        let client = AccessControlContractClient::new(&env, &contract_id);

        let super_admin = Address::generate(&env);
        let user = Address::generate(&env);
        let role = Symbol::new(&env, "minter");

        client.initialize(&super_admin);
        client.grant_role(&super_admin, &role, &user);

        let initial_ttl = env.as_contract(&contract_id, || {
            env.storage()
                .persistent()
                .get_ttl(&(role.clone(), user.clone()))
        });

        env.ledger()
            .set_sequence_number(env.ledger().sequence() + initial_ttl / 2);

        let ttl_before_read = env.as_contract(&contract_id, || {
            env.storage()
                .persistent()
                .get_ttl(&(role.clone(), user.clone()))
        });
        assert!(
            ttl_before_read < initial_ttl,
            "sanity check: TTL should have visibly decreased after advancing the ledger"
        );

        client.has_role(&role, &user);

        let ttl_after_read = env.as_contract(&contract_id, || {
            env.storage()
                .persistent()
                .get_ttl(&(role.clone(), user.clone()))
        });
        assert!(
            ttl_after_read > ttl_before_read,
            "has_role() should refresh the entry's TTL on read, not just on write"
        );
    }

    #[test]
    fn test_grant_and_check_role() {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register(AccessControlContract, ());
        let client = AccessControlContractClient::new(&env, &contract_id);

        let super_admin = Address::generate(&env);
        let user = Address::generate(&env);
        let role = Symbol::new(&env, "minter");

        client.initialize(&super_admin);
        assert!(!client.has_role(&role, &user));

        // The super admin can grant any role directly — require_role_admin
        // lets them bypass the admin check, no set_role_admin call needed.
        client.grant_role(&super_admin, &role, &user);
        assert!(client.has_role(&role, &user));
    }

    #[test]
    fn test_revoke_role() {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register(AccessControlContract, ());
        let client = AccessControlContractClient::new(&env, &contract_id);

        let super_admin = Address::generate(&env);
        let user = Address::generate(&env);
        let role = Symbol::new(&env, "minter");

        client.initialize(&super_admin);
        client.grant_role(&super_admin, &role, &user);
        assert!(client.has_role(&role, &user));

        client.revoke_role(&super_admin, &role, &user);
        assert!(!client.has_role(&role, &user));
    }

    #[test]
    fn test_revoking_admin_role_removes_access_to_every_administered_role() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(AccessControlContract, ());
        let client = AccessControlContractClient::new(&env, &contract_id);

        let super_admin = Address::generate(&env);
        let delegate = Address::generate(&env);
        let first_user = Address::generate(&env);
        let second_user = Address::generate(&env);
        let admin_role = Symbol::new(&env, "ops_admin");
        let first_role = Symbol::new(&env, "first_ops");
        let second_role = Symbol::new(&env, "second_ops");
        client.initialize(&super_admin);
        client.set_role_admin(&super_admin, &first_role, &admin_role);
        client.set_role_admin(&super_admin, &second_role, &admin_role);
        client.grant_role(&super_admin, &admin_role, &delegate);

        client.grant_role(&delegate, &first_role, &first_user);
        client.grant_role(&delegate, &second_role, &second_user);
        assert!(client.has_role(&first_role, &first_user));
        assert!(client.has_role(&second_role, &second_user));

        client.revoke_role(&super_admin, &admin_role, &delegate);
        assert!(!client.has_role(&admin_role, &delegate));
        assert!(client
            .try_grant_role(&delegate, &first_role, &Address::generate(&env))
            .is_err());
        assert!(client
            .try_grant_role(&delegate, &second_role, &Address::generate(&env))
            .is_err());
    }

    #[test]
    fn test_delegated_admin_can_grant_role() {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register(AccessControlContract, ());
        let client = AccessControlContractClient::new(&env, &contract_id);

        let super_admin = Address::generate(&env);
        let delegate = Address::generate(&env);
        let user = Address::generate(&env);
        let minter_role = Symbol::new(&env, "minter");
        let minter_admin_role = Symbol::new(&env, "minter_admin");

        client.initialize(&super_admin);

        // Super admin delegates admin rights over "minter" to minter_admin_role,
        // then grants that admin role to `delegate`.
        client.set_role_admin(&super_admin, &minter_role, &minter_admin_role);
        client.grant_role(&super_admin, &minter_admin_role, &delegate);

        // delegate can now grant "minter" without being the super admin.
        client.grant_role(&delegate, &minter_role, &user);
        assert!(client.has_role(&minter_role, &user));
    }

    #[test]
    #[should_panic(expected = "Error(Contract, #4)")]
    fn test_cannot_initialize_twice() {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register(AccessControlContract, ());
        let client = AccessControlContractClient::new(&env, &contract_id);

        let super_admin = Address::generate(&env);
        let attacker = Address::generate(&env);

        client.initialize(&super_admin);
        // A second initialize call must never succeed — otherwise anyone
        // could re-run it with their own address and hijack super admin.
        client.initialize(&attacker);
    }

    #[test]
    #[should_panic(expected = "Error(Contract, #2)")]
    fn test_unauthorized_caller_cannot_grant_role() {
        let env = Env::default();
        env.mock_all_auths();

        let contract_id = env.register(AccessControlContract, ());
        let client = AccessControlContractClient::new(&env, &contract_id);

        let super_admin = Address::generate(&env);
        let stranger = Address::generate(&env);
        let user = Address::generate(&env);
        let minter_role = Symbol::new(&env, "minter");
        let minter_admin_role = Symbol::new(&env, "minter_admin");

        client.initialize(&super_admin);
        client.set_role_admin(&super_admin, &minter_role, &minter_admin_role);

        // stranger holds no admin role for "minter" and isn't the super admin.
        client.grant_role(&stranger, &minter_role, &user);
    }

    #[test]
    fn test_role_admin_is_readable() {
        // set_role_admin had no read counterpart, unlike grant_role/has_role
        // — the permission graph could be written but never inspected, and
        // require_role_admin's "no admin role set" panic was the only way to
        // discover whether one was configured.
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(AccessControlContract, ());
        let client = AccessControlContractClient::new(&env, &contract_id);

        let super_admin = Address::generate(&env);
        let role = Symbol::new(&env, "minter");
        let admin_role = Symbol::new(&env, "minteradmin");
        client.initialize(&super_admin);

        assert_eq!(client.role_admin(&role), None);
        client.set_role_admin(&super_admin, &role, &admin_role);
        assert_eq!(client.role_admin(&role), Some(admin_role));
    }

    #[test]
    fn test_role_admin_refreshes_the_instance_ttl_of_an_aging_contract() {
        // RoleAdmin lives in instance storage, so reading it has to extend
        // the instance TTL like every other accessor in storage.rs. This
        // getter is the one path that reaches that storage without going
        // through get_super_admin first, so it has to extend on its own.
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(AccessControlContract, ());
        let client = AccessControlContractClient::new(&env, &contract_id);

        let super_admin = Address::generate(&env);
        let role = Symbol::new(&env, "minter");
        client.initialize(&super_admin);

        let initial_ttl = env.as_contract(&contract_id, || env.storage().instance().get_ttl());
        env.ledger()
            .set_sequence_number(env.ledger().sequence() + initial_ttl / 2);

        let ttl_before = env.as_contract(&contract_id, || env.storage().instance().get_ttl());
        assert!(
            ttl_before < initial_ttl,
            "precondition: the instance should have aged"
        );

        client.role_admin(&role);

        let ttl_after = env.as_contract(&contract_id, || env.storage().instance().get_ttl());
        assert!(
            ttl_after > ttl_before,
            "expected role_admin() to refresh the instance TTL ({ttl_before} -> {ttl_after})"
        );
    }

    /// Realistic usage sequence: the super admin sets up delegated
    /// administration for one role, the delegate onboards and then offboards
    /// a member, and the delegation is confirmed to stay scoped to that role.
    #[test]
    fn test_realistic_role_delegation_sequence() {
        let env = Env::default();
        env.mock_all_auths();
        let contract_id = env.register(AccessControlContract, ());
        let client = AccessControlContractClient::new(&env, &contract_id);

        let super_admin = Address::generate(&env);
        let delegate = Address::generate(&env);
        let member = Address::generate(&env);
        let minter = Symbol::new(&env, "minter");
        let minter_admin = Symbol::new(&env, "minter_admin");
        let pauser = Symbol::new(&env, "pauser");

        // 1. Deploy: nobody holds any role and no admin role is configured.
        client.initialize(&super_admin);
        assert_eq!(client.role_admin(&minter), None);
        assert!(!client.has_role(&minter_admin, &delegate));

        // 2. Super admin delegates "minter" administration to "minter_admin"
        //    and appoints the delegate; the configuration is readable.
        client.set_role_admin(&super_admin, &minter, &minter_admin);
        client.grant_role(&super_admin, &minter_admin, &delegate);
        assert_eq!(client.role_admin(&minter), Some(minter_admin.clone()));
        assert!(client.has_role(&minter_admin, &delegate));

        // 3. The delegate onboards a member without the super admin.
        client.grant_role(&delegate, &minter, &member);
        assert!(client.has_role(&minter, &member));

        // 4. The delegate offboards the member.
        client.revoke_role(&delegate, &minter, &member);
        assert!(!client.has_role(&minter, &member));

        // 5. Delegation is scoped: "pauser" has no admin role, so the
        //    delegate cannot grant it (RoleAdminNotSet).
        assert_eq!(
            client.try_grant_role(&delegate, &pauser, &member),
            Err(Ok(soroban_sdk::Error::from(
                AccessControlError::RoleAdminNotSet
            )))
        );
        assert!(!client.has_role(&pauser, &member));

        // 6. Only the super admin can change the delegation graph.
        assert_eq!(
            client.try_set_role_admin(&delegate, &pauser, &minter_admin),
            Err(Ok(soroban_sdk::Error::from(
                AccessControlError::NotSuperAdmin
            )))
        );
    }
}
