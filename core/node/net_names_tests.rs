use super::*;

#[test]
fn sync_names_are_mem_and_mesh() {
    // given: any node build
    // when: the node asks for the built syncs
    // then: two — in memory and its own mesh, in that order
    assert_eq!(sync(), vec!["mem", "mesh"]);
}

#[test]
fn transports_are_hyper_only() {
    // given: any node build
    // when: the node asks for the built transports
    // then: only hyper; mem can't be chosen from the config
    assert_eq!(transports(), vec!["hyper"]);
}

#[test]
fn discovery_has_hyperdht_and_no_mainline() {
    // given: any node build
    // when: the node asks for the built discovery sources
    let names = discovery();
    // then: invite, cache, hyperdht; no mainline
    assert_eq!(names, vec!["invite", "cache", "hyperdht"]);
}
