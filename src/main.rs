#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(any(windows, test))]
mod accounts;
mod billing;
#[cfg(any(windows, test))]
mod browser;
mod catalog;
#[cfg(windows)]
mod cli;
#[cfg(any(windows, test))]
mod cooldown;
mod data;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod executable;
#[cfg(windows)]
mod host_session;
#[cfg(windows)]
mod inventory;
#[cfg(all(test, not(windows)))]
#[path = "desktop/layout.rs"]
mod layout;
mod local;
#[cfg(windows)]
mod native;
#[cfg(windows)]
mod profiles;
mod providers;
#[cfg(windows)]
mod remote;
#[cfg(windows)]
mod sign_in;
#[cfg(windows)]
mod terminal;
#[cfg(windows)]
mod tools;
mod ui;
mod usage_cache;

#[cfg(windows)]
fn main() {
    if std::env::args().any(|a| a == "--check-cli") {
        for (i, name) in providers::names(false).iter().enumerate() {
            let Some((provider, _)) = name.split_once(' ') else {
                continue;
            };
            println!(
                "Profile {} {provider} {}",
                i + 1,
                crate::cli::open(i, true).err().unwrap_or("Ready")
            );
        }
        return;
    }
    if std::env::args().any(|a| a == "--check") {
        let (tx, rx) = std::sync::mpsc::channel();
        providers::refresh_native(tx, None, None);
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
