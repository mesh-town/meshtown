use super::unit_text;

#[test]
fn unit_runs_copy_and_restarts() {
    let text = unit_text("/usr/local/libexec/meshtown-tunnel");
    assert!(
        text.lines()
            .any(|l| l == "ExecStart=/usr/local/libexec/meshtown-tunnel tunnel-service run"),
        "{text}"
    );
    assert!(text.lines().any(|l| l == "Restart=always"), "{text}");
    assert!(
        text.lines().any(|l| l == "WantedBy=multi-user.target"),
        "{text}"
    );
}

#[test]
fn unit_has_no_sandbox() {
    let text = unit_text("/usr/local/libexec/meshtown-tunnel");
    assert!(!text.contains("Protect"), "{text}");
    assert!(!text.contains("Private"), "{text}");
    assert!(!text.contains("CapabilityBoundingSet"), "{text}");
}

#[test]
fn the_unit_sets_the_program_folders() {
    let text = unit_text("/usr/local/libexec/meshtown-tunnel");
    let service = text.split("[Service]\n").nth(1).expect("the section");
    let service = service.split("\n[").next().unwrap_or_default();
    let paths: Vec<&str> = service.lines().filter(|l| l.contains("PATH")).collect();
    assert_eq!(paths, ["Environment=PATH=/usr/sbin:/usr/bin:/sbin:/bin"]);
}
