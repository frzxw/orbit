#![cfg_attr(windows, windows_subsystem = "windows")]
mod accounts;
mod billing;
mod catalog;
mod cooldown;
mod data;
#[cfg(windows)]
mod desktop;
mod executable;
mod http;
mod install;
mod inventory;
#[cfg(all(test, not(windows)))]
#[path = "desktop/layout.rs"]
mod layout;
mod link;
mod local;
#[cfg(windows)]
mod native;
mod oauth;
#[allow(dead_code)]
mod profiles;
mod providers;
mod remote;
mod telemetry;
#[allow(dead_code)]
mod tools;
mod ui;
mod usage_cache;

#[cfg(windows)]
fn main() {
    if std::env::args().any(|a| a == "--check") {
        let (tx, rx) = std::sync::mpsc::channel();
        providers::refresh_native(tx, &accounts::load_profiles().unwrap_or_default(), None);
        let mut ok = true;
        for (index, result, plan) in rx {
            let status = match result {
                Ok(pair) if pair.iter().all(Option::is_some) => "OK",
                Ok(_) => "Partial",
                Err(e) => e,
            };
            println!(
                "Profile {} {status} {}",
                index + 1,
                plan.as_deref().unwrap_or("Unavailable")
            );
            ok &= status == "OK";
        }
        if !ok {
            std::process::exit(1);
        }
    } else {
        desktop::run()
    }
}

#[cfg(all(not(windows), feature = "portable-ui"))]
mod portable;
#[cfg(not(windows))]
mod preview;
#[cfg(not(windows))]
fn main() {
    #[cfg(feature = "portable-ui")]
    if !std::env::args().any(|a| a == "--preview") {
        return portable::run();
    }
    preview::run()
}
