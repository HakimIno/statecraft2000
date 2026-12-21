//! Loopback demonstration: one host and two remote governors in one process.
use game_core::commands::Command;
use server::{Host, Remote, governor_credentials, pump};
use simulation::{DEFAULT_SCENARIO, Simulation};
use std::process::ExitCode;

fn main() -> ExitCode {
    let session = Simulation::new(42);
    let credentials = governor_credentials(&session.snapshot());
    let mut host = Host::new(session, DEFAULT_SCENARIO, credentials);
    let mut remotes: Vec<Remote> = ["nation-1", "nation-2"]
        .into_iter()
        .map(|credential| Remote::join(&mut host, credential))
        .collect();
    pump(&mut host, &mut remotes);
    let baseline = remotes[0].link.bytes_to_client();

    let nation = |r: &Remote, i: usize| r.client.view().unwrap().nations[i].id;
    let (own, other) = (nation(&remotes[0], 0), nation(&remotes[0], 1));
    for (nation, _) in [(own, ()), (other, ())] {
        let (_, frame) = remotes[0].client.submit(Command::SetPermitFee {
            nation,
            fee_minor: 2000,
        });
        remotes[0].link.send_to_host(frame);
    }
    let (lower, foreign) = (1, 2);
    pump(&mut host, &mut remotes);

    for tick in 1..=200 {
        if let Err(e) = host.step() {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
        // Nation 2's link loses everything for 30 ticks, then recovers.
        if (60..90).contains(&tick) {
            host.outgoing(remotes[1].id);
        }
        pump(&mut host, &mut remotes);
    }

    println!("Loopback host at tick {}", host.tick().get());
    println!("  baseline frame set: {baseline} bytes");
    for (name, r) in ["nation-1", "nation-2"].iter().zip(&remotes) {
        let view = r.client.view().unwrap();
        let expected = host.snapshot().view_for(r.client.actor());
        println!(
            "  {name}: actor {} | {} bytes received | largest frame {} | resyncs {} | view matches host: {}",
            r.client.actor().unwrap().0,
            r.client.bytes_received(),
            r.link.largest_to_client(),
            r.client.resyncs(),
            view == &expected
        );
    }
    let c = &remotes[0].client;
    println!(
        "  request {lower} (own nation): {:?}",
        c.outcome(lower).unwrap()
    );
    println!(
        "  request {foreign} (other nation): {:?}",
        c.outcome(foreign).unwrap()
    );
    ExitCode::SUCCESS
}
