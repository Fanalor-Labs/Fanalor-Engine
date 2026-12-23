//! The Network window: how many clients Play starts, how bad the network
//! between them is, and what each one sees.
//!
//! Unity's Multiplayer Play Mode and its Network Simulator in one window:
//! the conditions apply to every link of the session live (see
//! [`crate::netplay`]); the counters are the connections' own, and the same
//! numbers reach the Profiler as `net …` counters every frame.

use crate::editor::Editor;
use crate::netplay::{ReplicatedCounts, MAX_CLIENTS};
use fanalor_core::egui::{self, Ui};
use fanalor_core::net::PeerId;
use fanalor_core::UiFrame;

mod map;

use map::map;

pub(crate) fn show(editor: &mut Editor, ui: &mut Ui, frame: &mut UiFrame<'_>) {
    if !editor.netplay.open {
        return;
    }
    let mut open = true;
    egui::Window::new("Network")
        .open(&mut open)
        .default_size([420.0, 480.0])
        .show(ui.ctx(), |ui| contents(editor, ui, frame));
    editor.netplay.open = open;
}

fn contents(editor: &mut Editor, ui: &mut Ui, frame: &UiFrame<'_>) {
    let running = editor.netplay.is_running();
    ui.add_enabled_ui(!running, |ui| {
        ui.horizontal(|ui| {
            ui.label("Clients on Play");
            ui.add(egui::DragValue::new(&mut editor.netplay.clients).range(0..=MAX_CLIENTS));
        })
        .response
        .on_hover_text(
            "Play hosts this world as a listen server and starts this many clients \
             in the editor. 0 plays offline.",
        );
    });
    if let Some(restarted) = editor.netplay.restarted() {
        ui.label(egui::RichText::new(restarted).weak());
    }
    let quit = editor.netplay.quit();
    if quit > 0 {
        let s = if quit == 1 { "" } else { "s" };
        ui.label(egui::RichText::new(format!("{quit} client{s} quit, as their game asked")).weak());
    }

    ui.separator();
    ui.strong("Conditions, every link, both ways");
    let c = &mut editor.netplay.conditions;
    let mut latency = c.latency.as_secs_f64() * 1000.0;
    let mut jitter = c.jitter.as_secs_f64() * 1000.0;
    let mut loss = f64::from(c.loss) * 100.0;
    let mut bandwidth = f64::from(c.bandwidth) / 1000.0;
    ui.add(
        egui::Slider::new(&mut latency, 0.0..=500.0)
            .text("latency")
            .suffix(" ms"),
    );
    ui.add(
        egui::Slider::new(&mut jitter, 0.0..=200.0)
            .text("jitter")
            .suffix(" ms"),
    );
    ui.add(
        egui::Slider::new(&mut loss, 0.0..=50.0)
            .text("loss")
            .suffix(" %"),
    );
    ui.add(
        egui::Slider::new(&mut bandwidth, 0.0..=1000.0)
            .text("bandwidth (0: none)")
            .suffix(" KB/s"),
    );
    c.latency = std::time::Duration::from_secs_f64(latency.max(0.0) / 1000.0);
    c.jitter = std::time::Duration::from_secs_f64(jitter.max(0.0) / 1000.0);
    c.loss = (loss / 100.0).clamp(0.0, 1.0) as f32;
    c.bandwidth = (bandwidth.max(0.0) * 1000.0) as u32;

    ui.separator();
    if !running {
        ui.weak("not playing with clients");
        return;
    }
    ui.strong("Server");
    let server = frame.net.replication().and_then(|r| r.server());
    egui::Grid::new("network-server")
        .striped(true)
        .show(ui, |ui| {
            header(ui);
            for peer in frame.net.peers().collect::<Vec<_>>() {
                connection(ui, &format!("{peer}"), frame.net, peer);
                match server.and_then(|s| s.stats(peer)) {
                    Some(stats) => ui.label(stats.relevant.to_string()),
                    None => ui.weak("–"),
                }
                .on_hover_text("replicated entities relevant to this client");
                ui.end_row();
            }
        });
    if let Some(interest) = server.and_then(|s| s.interest()) {
        ui.weak(format!(
            "interest: {:.1} units (leaving at {:.1}); circles on each map",
            interest.radius,
            interest.leave_radius(interest.radius)
        ));
    }
    ui.separator();
    for (n, client) in editor.netplay.clients().iter().enumerate() {
        // By its id, not its place: one that quit leaves a gap rather than
        // renaming the clients after it.
        let id = client
            .net()
            .local_id()
            .map_or(n + 1, |peer| peer.0 as usize);
        ui.strong(format!("Client {id}"));
        egui::Grid::new(("network-client", n))
            .striped(true)
            .show(ui, |ui| {
                header(ui);
                connection(ui, "server", client.net(), PeerId::SERVER);
                ui.end_row();
            });
        if let Some(stats) = client
            .net()
            .replication()
            .and_then(|r| r.client())
            .map(|c| c.stats())
        {
            let counts = ReplicatedCounts::of(client.world());
            ui.label(format!(
                "{} entities ({} 2D, {} 3D; {} out of interest, {} of the level \
                 waiting), drawn {:.0} ms behind (jitter {:.0} ms)",
                stats.entities,
                counts.d2,
                counts.d3,
                stats.out_of_interest,
                stats.level_waiting,
                stats.delay.as_secs_f64() * 1000.0,
                stats.jitter.as_secs_f64() * 1000.0
            ));
        }
        map(ui, client, frame);
    }
}

fn header(ui: &mut Ui) {
    for title in [
        "peer",
        "RTT",
        "sent",
        "received",
        "packets out/in",
        "relevant",
    ] {
        ui.weak(title);
    }
    ui.end_row();
}

fn connection(ui: &mut Ui, name: &str, net: &fanalor_core::Net, peer: PeerId) {
    ui.label(name);
    match net.stats(peer) {
        Some(stats) => {
            ui.label(format!("{:.0} ms", stats.rtt.as_secs_f64() * 1000.0));
            ui.label(kilobytes(stats.bytes_sent));
            ui.label(kilobytes(stats.bytes_received));
            ui.label(format!("{}/{}", stats.packets_sent, stats.packets_received));
        }
        None => {
            ui.weak("connecting…");
        }
    }
}

fn kilobytes(bytes: u64) -> String {
    format!("{:.1} KB", bytes as f64 / 1000.0)
}
