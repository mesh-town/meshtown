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
