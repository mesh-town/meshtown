//! Contract suites for any connection, transport and discovery; compiled only in test builds.
//! An adapter plugs a suite in with one macro line in its own `contract_tests` file; `helpers` holds the shared helpers.
//!
//! Other modules:
//! - `connector` — connector contract suite and its `connector_contract!` macro
//! - `discovery` — discovery contract suite and its `discovery_contract!` macro
//! - `helpers` — the harness traits, node seeds, `secret`, `pid` and the step time limit
//! - `membership` — membership contract suite for a broadcast topic
//! - `replica` — replica contract suite and its `replica_contract!` macro
//! - `replica_cases` — replica contract cases that use one node
//! - `replica_sync_cases` — replica contract cases that use two nodes: reconciliation and related cases
//! - `transport` — transport contract suite and its `transport_contract!` macro
//! - `transport_cases` — helpers and cases for transport suites: connect, stream echo, bulk exchange
//! - `transport_diag` — contract suite for connection diagnostics and path-change events

pub(crate) mod connector;
pub(crate) mod discovery;
mod helpers;
pub(crate) mod membership;
pub(crate) mod replica;
pub(crate) mod replica_cases;
pub(crate) mod replica_sync_cases;
pub(crate) mod transport;
pub(crate) mod transport_cases;
pub(crate) mod transport_diag;

pub(crate) use helpers::{
    must_finish, must_finish_within, pid, secret, ConnectorHarness, DiscoveryHarness, Harness,
    RawPut, SyncPair, SEED_A, SEED_B, SEED_C, STEP,
};
