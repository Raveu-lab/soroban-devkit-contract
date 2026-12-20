# dao-voting

On-chain proposal and voting — one-address-one-vote governance. Anyone can create a proposal; any address can vote once per proposal (for or against) before its deadline. After the deadline, anyone can finalize it. A simple majority determines the outcome: `for_votes > against_votes` → Passed; a tie counts as Rejected. The contract only records outcomes — it does not execute anything itself, so pairing it with `access-control` or `multisig` to gate an action on a result is left to the composing contract.

## Public functions

### `propose(env, proposer, description, voting_duration) → u32`

Creates a new proposal. `proposer` must authorize the call. `voting_duration` is the number of seconds from now until the voting deadline and must be greater than zero — a zero duration would create a proposal that is immediately un-votable. Returns the new proposal's integer ID.

Panics with `InvalidVotingDuration` (#5) if `voting_duration` is 0.

### `vote(env, voter, proposal_id, support)`

Casts a vote on an active proposal. `voter` must authorize the call. Pass `support = true` to vote for the proposal, `false` to vote against it. Each address may vote at most once per proposal.

Panics with `WrongPhase` (#4) if the proposal is not `Active` or if the deadline has already passed.  
Panics with `AlreadyVoted` (#2) if the caller already voted on this proposal.

### `finalize(env, caller, proposal_id) → bool`

Finalizes a proposal once its deadline has passed. Any address may call this — it just records the already-determined outcome. Returns `true` if the proposal passed (`for_votes > against_votes`), `false` otherwise (including ties).

Panics with `NotActive` (#3) if the proposal has already been finalized.  
Panics with `WrongPhase` (#4) if the deadline has not yet passed.

### `get_proposal(env, proposal_id) → Proposal`

Returns the full state of a proposal: proposer address, description, deadline, `for_votes`, `against_votes`, and current `ProposalStatus` (`Active`, `Passed`, or `Rejected`).

Panics with `ProposalNotFound` (#1) if no proposal exists with that ID.

## Usage example

```rust
// Create a proposal with a 7-day voting window (7 * 24 * 3600 = 604_800 seconds)
let id = client.propose(&proposer, &String::from_str(&env, "Raise the fee cap"), &604_800);

// Two voters cast their votes
client.vote(&voter_a, &id, &true);   // for
client.vote(&voter_b, &id, &false);  // against

// Anyone can finalize once the deadline has passed
let passed = client.finalize(&anyone, &id);  // true if for_votes > against_votes

// Inspect the result
let proposal = client.get_proposal(&id);
assert_eq!(proposal.status, ProposalStatus::Passed);
```

## Events

| Topic        | Data           | Emitted by    |
|--------------|----------------|---------------|
| `proposed`, proposer | `(id, deadline)` | `propose`  |
| `voted`, voter       | `(id, support)`  | `vote`     |
| `finalized`, caller  | `(id, passed)`   | `finalize` |
