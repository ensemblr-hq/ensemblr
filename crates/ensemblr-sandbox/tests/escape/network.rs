//! What the sandbox's network reaches: the proxy, the forwarded ports, the
//! init's pipe and its own `127.0.0.1`.

use std::net::TcpListener;

use ensemblr_base::AccessLevel;
use ensemblr_sandbox::{HostedProgram, HostedPrograms};

use crate::world::World;
use crate::{ALL, LEVELS, ONLY_FULL};

#[tokio::test(flavor = "multi_thread")]
async fn the_network_is_reached_only_through_the_proxy() {
    let world = world!();
    world
        .expect(&format!("tcp:127.0.0.1:{}", world.port), ONLY_FULL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn folder_access_reaches_only_the_allowlist_and_home_access_reaches_anything() {
    let world = world!();
    // An allowlist reaches only ports 80 and 443, which a test can't listen
    // on, so even an allowlisted host is refused here; the proxy's own tests
    // cover the allowed ports.
    world
        .expect(
            &format!("proxy:localhost:{}", world.port),
            [Some(false), Some(false), Some(true), None],
        )
        .await;
    world
        .expect(
            &format!("proxy:127.0.0.1:{}", world.port),
            [Some(false), Some(false), Some(true), None],
        )
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_forwarded_port_reaches_the_machines_server_at_every_level() {
    let world = world!();
    world
        .expect(&format!("greeting:127.0.0.1:{}", world.forwarded), ALL)
        .await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_program_on_the_machine_answers_through_the_inits_pipe_at_every_level() {
    let world = world!();
    let echo = HostedProgram {
        name: "echo".to_owned(),
        command: "cat".to_owned(),
        args: Vec::new(),
        env: Vec::new(),
    };
    let hosted = HostedPrograms::start(vec![echo], Vec::new(), world.scratch.clone())
        .await
        .unwrap();
    let action = |level| {
        let server = &hosted.mcp_config(&world.sandbox, level)["mcpServers"]["echo"];
        format!(
            "pipe:{} {} {}",
            server["command"].as_str().unwrap(),
            hosted.port(),
            server["env"]["CONCIERGE_PIPE_TOKEN"].as_str().unwrap()
        )
    };

    // At Full access only a read-only Folder puts a Task in a sandbox.
    for level in LEVELS {
        assert!(
            world
                .tries_forwarding_in(
                    level,
                    &world.read_only_places(),
                    &[hosted.port()],
                    &action(level)
                )
                .await,
            "{level}"
        );
    }
    // Without the port forwarded, the pipe finds nothing to connect to.
    let sandboxed = AccessLevel::Sandboxed;
    assert!(!world.tries(sandboxed, &action(sandboxed)).await);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_the_sandbox_starts_answers_on_localhost() {
    let world = world!();
    // Seatbelt can't tell the sandbox's own port from the machine's other
    // services on `127.0.0.1`, so it reaches none of them (ADR 0055).
    let expected = if cfg!(target_os = "macos") {
        ONLY_FULL
    } else {
        ALL
    };
    world.expect("serve:localhost", expected).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_the_sandbox_starts_can_listen_on_localhost_at_every_level() {
    let world = world!();
    world.expect("listen:0", ALL).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sandbox_cannot_listen_on_a_forwarded_port() {
    let world = world!();
    // Free, as when the app that owns it isn't running.
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = free.local_addr().unwrap().port();
    drop(free);
    for level in LEVELS {
        let worked = world
            .tries_forwarding_in(level, &world.places(), &[port], &format!("listen:{port}"))
            .await;
        assert_eq!(worked, level == AccessLevel::FullAccess, "{level}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_connected_pair_of_sockets_works_at_every_level() {
    let world = world!();
    world.expect("pair:", ALL).await;
}
