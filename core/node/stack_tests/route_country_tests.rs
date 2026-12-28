//! Tests of the exit choice by country (`proxy/route_country.rs`): the candidates, their order, the
//! refusal and the end of an open connection.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::exit::test_support::Scripted;
use crate::exit::{EXIT_CODE_OK, EXIT_PROTOCOL_VERSION};
use crate::members::membership::Members;
use crate::node::node_state::announce_exit;
use crate::proxy::domains::DomainList;
use crate::proxy::path::open_through_exits;
use crate::proxy::route::{Route, RouteCtx};
use crate::proxy::route_country::{country_exits, ExitChoice, Town};
use crate::site_checks::geoip::{self, Country};
use crate::transport::net::facade::test_support::{pid, secret, within};
use crate::transport::net::mem::MemSyncNet;
use crate::transport::net::{
    PeerId, Replica, ServiceHandler, SyncBackend, SyncCtx, REPLICA_DOMAINS, REPLICA_NET,
};

/// The seed of this node.
const ME: u8 = 1;
/// A wait that must not end is watched this long.
const WATCH: Duration = Duration::from_millis(200);

/// A member of the rig: seed, country, exit flag, online.
type Person = (u8, Option<&'static str>, bool, bool);

struct Rig {
    route: RouteCtx,
    members: Members,
    shared: Arc<dyn Replica>,
    authors: HashMap<u8, Arc<dyn Replica>>,
    delays: Arc<Mutex<HashMap<PeerId, u64>>>,
    _keep: Vec<Box<dyn std::any::Any>>,
}

fn ru() -> Country {
    Country::parse("RU").unwrap()
}

fn choice(exits: &[u8], country: Option<&str>) -> ExitChoice {
    ExitChoice {
        exits: exits.iter().map(|seed| pid(*seed)).collect(),
        country: country.map(|c| Country::parse(c).unwrap()),
    }
}

fn exits(seeds: &[u8]) -> Route {
    Route::Exits(seeds.iter().map(|seed| pid(*seed)).collect())
}

/// The shared replica of another member; `keep` holds its backend.
async fn author(
    sync: &Arc<MemSyncNet>,
    ctx: SyncCtx,
    keep: &mut Vec<Box<dyn std::any::Any>>,
) -> Arc<dyn Replica> {
    let backend = sync.backend(ctx);
    let replica = backend.open_replica(REPLICA_NET).await.unwrap();
    keep.push(Box::new(backend));
    replica
}

async fn rig(people: &[Person]) -> Rig {
    let sync = MemSyncNet::new();
    let ctx = |seed: u8| SyncCtx {
        secret: secret(seed),
        network_seed: [9; 32],
        store_dir: None,
    };
    let mine = sync.backend(ctx(ME));
    let shared = mine.open_replica(REPLICA_NET).await.unwrap();
    let own = mine.open_replica(REPLICA_DOMAINS).await.unwrap();
    let list = DomainList::open(shared.clone(), own).await.unwrap();
    let members = Members::default();
    let mut authors: HashMap<u8, Arc<dyn Replica>> = HashMap::new();
    let mut keep: Vec<Box<dyn std::any::Any>> = Vec::new();
    for &(seed, country, exit, online) in people {
        let replica = match seed {
            ME => shared.clone(),
            _ => author(&sync, ctx(seed), &mut keep).await,
        };
        announce_exit(replica.as_ref(), exit).await.unwrap();
        if let Some(country) = country {
            let country = Country::parse(country).unwrap();
            geoip::announce_country(replica.as_ref(), country)
                .await
                .unwrap();
        }
        if online {
            members.add_verified_conn(pid(seed));
        }
        authors.insert(seed, replica);
    }
    for seed in authors.keys().filter(|seed| **seed != ME) {
        shared.start_sync().await.unwrap();
        authors[seed].start_sync().await.unwrap();
        shared.sync_with(pid(*seed)).await.unwrap();
    }
    let delays: Arc<Mutex<HashMap<PeerId, u64>>> = Default::default();
    let source = delays.clone();
    let route = RouteCtx::new(members.clone(), list, pid(ME), vec![])
        .with_delay(Arc::new(move |id| source.lock().unwrap().get(id).copied()));
    keep.push(Box::new((sync, mine)));
    Rig {
        route,
        members,
        shared,
        authors,
        delays,
        _keep: keep,
    }
}

impl Rig {
    fn delay(&self, seed: u8, ms: u64) {
        self.delays.lock().unwrap().insert(pid(seed), ms);
    }

    async fn now(&self) -> Route {
        self.route.choose_now().await.unwrap()
    }

    /// Waits on the drop of the exit `seed` in a task of its own.
    fn dropped(&self, seed: u8) -> tokio::task::JoinHandle<()> {
        let route = self.route.clone();
        crate::node::output::spawn(async move { route.wait_until_exit_dropped(pid(seed)).await })
    }
}

async fn still_waits(task: &mut tokio::task::JoinHandle<()>) -> bool {
    tokio::time::timeout(WATCH, task).await.is_err()
}

#[tokio::test]
async fn a_country_gives_every_online_exit_of_it() {
    let rig = rig(&[
        (ME, Some("RU"), true, true),
        (2, Some("RU"), true, true),
        (3, Some("RU"), true, true),
        (4, Some("DE"), true, true),
        (5, Some("RU"), false, true),
        (6, Some("RU"), true, false),
    ])
    .await;
    rig.delay(2, 10);
    rig.delay(3, 20);
    rig.route.set_choice(choice(&[], Some("RU")));

    assert_eq!(rig.now().await, exits(&[2, 3]));
}

#[tokio::test]
async fn named_exits_go_before_the_country() {
    let rig = rig(&[(2, Some("RU"), true, true), (3, Some("RU"), true, true)]).await;
    rig.delay(2, 1);
    rig.delay(3, 100);
    rig.route.set_choice(choice(&[3], Some("RU")));

    assert_eq!(rig.now().await, exits(&[3, 2]));
}

#[tokio::test]
async fn the_lowest_delay_goes_first_and_unknown_delay_last() {
    let rig = rig(&[
        (2, Some("RU"), true, true),
        (3, Some("RU"), true, true),
        (4, Some("RU"), true, true),
        (5, Some("RU"), true, true),
        (6, Some("RU"), true, true),
    ])
    .await;
    rig.delay(3, 90);
    rig.delay(5, 7);
    rig.route.set_choice(choice(&[], Some("RU")));

    let mut unknown = [pid(2), pid(4), pid(6)];
    unknown.sort();
    let mut want = vec![pid(5), pid(3)];
    want.extend(unknown);
    assert_eq!(rig.now().await, Route::Exits(want));
}

#[tokio::test]
async fn the_exit_that_opened_the_last_connection_stays_first() {
    let rig = rig(&[(2, Some("RU"), true, true), (3, Some("RU"), true, true)]).await;
    rig.delay(2, 5);
    rig.delay(3, 500);
    rig.route.set_choice(choice(&[], Some("RU")));

    rig.route.note_opened(pid(3));

    assert_eq!(rig.now().await, exits(&[3, 2]));
}

#[tokio::test]
async fn no_exit_in_the_country_refuses_when_strict_and_goes_direct_otherwise() {
    const WHY: &str = "no exit in the chosen country is online";
    let empty = rig(&[(2, Some("DE"), true, true)]).await;
    empty.route.set_choice(choice(&[], Some("RU")));
    assert_eq!(empty.now().await, Route::Refuse(WHY));

    // A named exit that is offline gives the same text: the country is the wider choice.
    let named = rig(&[(2, Some("DE"), true, false)]).await;
    named.route.set_choice(choice(&[2], Some("RU")));
    assert_eq!(named.now().await, Route::Refuse(WHY));

    let loose = empty.route.clone().with_strict(Arc::new(|| false));
    assert_eq!(loose.choose_noted().await.unwrap(), (Route::Direct, true));
}

#[tokio::test]
async fn a_member_without_a_country_is_not_a_candidate() {
    let rig = rig(&[(2, None, true, true), (3, Some("RU"), true, true)]).await;
    rig.delay(2, 1);
    rig.route.set_choice(choice(&[], Some("RU")));

    assert_eq!(rig.now().await, exits(&[3]));
}

#[tokio::test]
async fn a_silent_exit_gives_way_to_the_next_one() {
    let rig = rig(&[(2, Some("RU"), true, true), (3, Some("RU"), true, true)]).await;
    rig.delay(2, 1);
    rig.delay(3, 100);
    rig.route.set_choice(choice(&[], Some("RU")));
    assert_eq!(rig.now().await, exits(&[2, 3]));
    let mut cfg = super::path_busy_tests::config_with(&[2], || {
        Arc::new(Scripted::new(&[EXIT_PROTOCOL_VERSION, EXIT_CODE_OK])) as Arc<dyn ServiceHandler>
    })
    .await;
    cfg.route = rig.route.clone();

    let opened = within(
        "open through the exits",
        open_through_exits(&cfg, &[pid(2), pid(3)], "example.com", 443),
    )
    .await;

    assert!(opened.is_ok(), "the second exit answers");
    assert_eq!(rig.now().await, exits(&[3, 2]));
}

#[tokio::test]
async fn a_lost_exit_is_replaced_without_an_edit() {
    let rig = rig(&[(2, Some("RU"), true, true), (3, Some("RU"), true, true)]).await;
    rig.delay(2, 1);
    rig.route.set_choice(choice(&[], Some("RU")));
    rig.route.note_opened(pid(2));

    rig.members.remove_verified_conn(pid(2));

    assert_eq!(rig.now().await, exits(&[3]));
}

#[tokio::test]
async fn another_country_closes_the_connection() {
    let rig = rig(&[(2, Some("RU"), true, true)]).await;
    rig.route.set_choice(choice(&[], Some("RU")));
    let mut wait = rig.dropped(2);
    assert!(still_waits(&mut wait).await);

    rig.route.set_choice(choice(&[], Some("DE")));

    within("the wait ends", wait).await.unwrap();
}

#[tokio::test]
async fn an_exit_outside_the_country_is_dropped_at_once() {
    let rig = rig(&[(2, Some("DE"), true, true)]).await;
    rig.route.set_choice(choice(&[], Some("RU")));

    within("the wait ends", rig.dropped(2)).await.unwrap();
}

#[tokio::test]
async fn going_offline_does_not_count_as_a_new_choice() {
    let rig = rig(&[(2, Some("RU"), true, true)]).await;
    rig.route.set_choice(choice(&[], Some("RU")));
    let mut wait = rig.dropped(2);
    assert!(still_waits(&mut wait).await);

    rig.members.remove_verified_conn(pid(2));
    let german = Country::parse("DE").unwrap();
    geoip::announce_country(rig.authors[&2].as_ref(), german)
        .await
        .unwrap();
    rig.shared.sync_with(pid(2)).await.unwrap();
    assert_eq!(
        geoip::read_countries(rig.shared.as_ref()).await.unwrap()[&pid(2)],
        german
    );
    rig.route.set_choice(choice(&[], Some("RU")));

    assert!(still_waits(&mut wait).await);
    assert_ne!(ru(), german);
    wait.abort();
}

#[tokio::test]
async fn naming_the_same_exit_keeps_the_connection() {
    let rig = rig(&[(2, Some("RU"), true, true)]).await;
    rig.route.set_choice(choice(&[], Some("RU")));
    let mut wait = rig.dropped(2);
    assert!(still_waits(&mut wait).await);

    rig.route.set_choice(choice(&[2], None));
    assert!(still_waits(&mut wait).await);

    rig.route.set_choice(choice(&[], None));
    within("the wait ends", wait).await.unwrap();
}

#[tokio::test]
async fn the_snapshot_gets_the_country_and_the_last_good_exit() {
    let rig = rig(&[(2, Some("RU"), true, true)]).await;
    rig.route.set_choice(choice(&[], Some("RU")));
    rig.route.note_opened(pid(2));

    let seen = rig.route.exit_country();

    assert_eq!(seen.country, Some(ru()));
    assert_eq!(seen.last_good, Some(pid(2)));
}

#[test]
fn a_country_asks_every_exit_of_the_network() {
    let serving: HashMap<PeerId, bool> = [(pid(3), true)].into_iter().collect();

    let named = choice(&[2], None).asked(&serving);
    let country = choice(&[2], Some("RU")).asked(&serving);

    assert_eq!(named, vec![pid(2)]);
    assert_eq!(country, vec![pid(2), pid(3)]);
}

#[test]
fn the_exits_of_a_country_are_online_other_exits() {
    let online: HashSet<PeerId> = [pid(ME), pid(2), pid(3)].into_iter().collect();
    let serving: HashMap<PeerId, bool> = [(ME, true), (2, true), (3, false), (4, true)]
        .into_iter()
        .map(|(seed, exit)| (pid(seed), exit))
        .collect();
    let town = Town {
        me: pid(ME),
        online: &online,
        serving: &serving,
    };

    let exits = country_exits(&town, |_| true, None, |_| None);

    assert_eq!(exits, vec![pid(2)]);
}
