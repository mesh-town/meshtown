//! Test of the start of the announcer of own sites.

use crate::members::network_key::NetworkKey;
use crate::node::start::boot::boot_endpoint;
use crate::node::start::network::spawn_network;
use crate::node::start::serving::setup_serving;
use crate::node::NodeConfig;

#[tokio::test]
async fn announcer_task_is_kept_and_ends_with_the_node() {
    let cfg = NodeConfig::for_loopback_test(NetworkKey::generate().unwrap());
    let mut boot = boot_endpoint(&cfg).await.unwrap();
    let (net, inbound) = spawn_network(&cfg, &boot).await.unwrap();
    let access = super::access_wiring::access_start(&cfg, boot.id, &inbound.cache);
    let serving = setup_serving(&cfg, &mut boot, &net, access).await.unwrap();
    let before = boot.background_abort_handles.len();
    super::sites::spawn_site_announce(&mut boot, &net, &serving.domain_list);
    assert_eq!(boot.background_abort_handles.len(), before + 1);
    let last = boot.background_abort_handles.last().unwrap().clone();
    boot.background_abort_handles.iter().for_each(|t| t.abort());
    net.stack.close().await;
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while !last.is_finished() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the announcer task must end when the node stops");
}

#[tokio::test]
async fn checker_task_is_kept_and_ends_with_the_node() {
    let cfg = NodeConfig::for_loopback_test(NetworkKey::generate().unwrap());
    let mut boot = boot_endpoint(&cfg).await.unwrap();
    let (net, _inbound) = spawn_network(&cfg, &boot).await.unwrap();
    let before = boot.background_abort_handles.len();
    super::sites::spawn_site_check(&mut boot, &net);
    assert_eq!(boot.background_abort_handles.len(), before + 1);
    let last = boot.background_abort_handles.last().unwrap().clone();
    boot.background_abort_handles.iter().for_each(|t| t.abort());
    net.stack.close().await;
    tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while !last.is_finished() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the checker task must end when the node stops");
}

#[tokio::test]
async fn checker_task_is_started_and_sets_the_state_of_a_new_row() {
    let cfg = NodeConfig::for_loopback_test(NetworkKey::generate().unwrap());
    let mut boot = boot_endpoint(&cfg).await.unwrap();
    let (net, inbound) = spawn_network(&cfg, &boot).await.unwrap();
    let access = super::access_wiring::access_start(&cfg, boot.id, &inbound.cache);
    setup_serving(&cfg, &mut boot, &net, access).await.unwrap();
    // the serving setup already started the checker; it checks a row that comes later
    net.sites.set_sites(vec![crate::ports_sharing::Site {
        name: "no-such-site.invalid".into(),
        ports: vec![80],
        audience: crate::ports_sharing::Audience::All,
    }]);
    tokio::time::timeout(std::time::Duration::from_secs(10), async {
        while net.sites.sites_with_state()[0].1 == crate::ports_sharing::SiteState::Unknown {
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the checker must set a state");
    boot.background_abort_handles.iter().for_each(|t| t.abort());
    net.stack.close().await;
}
