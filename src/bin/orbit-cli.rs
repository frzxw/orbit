//! JSON interface for local tools. Commands never accept shell fragments.
#[path = "../catalog.rs"]
mod catalog;
#[path = "orbit-cli/estimate.rs"]
mod estimate;
#[path = "../executable.rs"]
mod executable;
#[path = "../local.rs"]
mod local;
#[path = "../profiles.rs"]
mod profiles;
#[path = "../remote.rs"]
mod remote;
#[path = "../terminal.rs"]
mod terminal;
#[path = "../tools.rs"]
mod tools;
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    env, fs,
    io::Read,
    path::PathBuf,
    process::Stdio,
    time::{Duration, Instant},
};
type Result<T> = std::result::Result<T, &'static str>;

fn identity(id: &str) -> Result<String> {
    let dir = profiles::folder("agy", id)?
        .or_else(|| {
            env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
        })
        .ok_or("No home.")?;
    let data = fs::read(dir.join(".gemini/antigravity-cli/antigravity-oauth-token"))
        .map_err(|_| "Sign in to this agy profile.")?;
    let value: Value = serde_json::from_slice(&data).map_err(|_| "Unreadable login.")?;
    value["id_token_email"]
        .as_str()
        .filter(|s| s.contains('@'))
        .map(str::to_ascii_lowercase)
        .ok_or("Account identity unknown.")
}
fn models(id: &str) -> Result<(String, Vec<String>)> {
    let who = identity(id)?;
    let mut cmd = profiles::command("agy", id, false)?;
    let mut child = cmd
        .arg("models")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| "Could not start agy.")?;
    let stdout = child.stdout.take().ok_or("Missing output.")?;
    let reader = std::thread::spawn(move || {
        let mut data = Vec::new();
        stdout
            .take(1024 * 1024)
            .read_to_end(&mut data)
            .map(|_| data)
    });
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => break,
            Ok(None) if start.elapsed() < Duration::from_secs(30) => {
                std::thread::sleep(Duration::from_millis(60))
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("Model discovery failed or timed out.");
            }
        }
    }
    let output = reader
        .join()
        .ok()
        .and_then(|r| r.ok())
        .ok_or("No model response.")?;
    if identity(id)? != who {
        return Err("Account changed during discovery.");
    }
    let ids = parse_models(&String::from_utf8_lossy(&output));
    if ids.is_empty() {
        return Err("No supported model list returned.");
    }
    Ok((who, ids))
}
fn parse_models(text: &str) -> Vec<String> {
    let mut ids: Vec<_> = text
        .lines()
        .filter_map(|l| l.split_once('\t').map(|p| p.0))
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 128
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
        .map(str::to_string)
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}
fn plan(model: &str, n: usize) -> Result<Value> {
    if !(1..=100).contains(&n) {
        return Err("Choose between 1 and 100 profiles.");
    }
    let ids = profiles::list("agy")?;
    let mut seen = HashSet::new();
    let mut chosen = Vec::new();
    let mut unknown = Vec::new();
    for chunk in ids.chunks(4) {
        std::thread::scope(|scope| {
            let tasks: Vec<_> = chunk
                .iter()
                .map(|id| (id, scope.spawn(move || models(id))))
                .collect();
            for (id, task) in tasks {
                match task.join() {
                    Ok(Ok((email, models))) => {
                        if chosen.len() < n
                            && models.iter().any(|v| v == model)
                            && seen.insert(email)
                        {
                            chosen.push(id)
                        }
                    }
                    _ => unknown.push(id),
                }
            }
        });
        if chosen.len() == n {
            break;
        }
    }
    Ok(
        json!({"model":model,"requested":n,"shortfall":n-chosen.len(),"profiles":chosen,"unverified":unknown,"executed":false}),
    )
}
fn codex_models(id: &str) -> Result<Value> {
    let dir = profiles::folder("codex", id)?
        .or_else(|| {
            env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
                .map(|v| PathBuf::from(v).join(".codex"))
        })
        .ok_or("No home.")?;
    let bytes = fs::read(dir.join("models_cache.json"))
        .map_err(|_| "Open Codex in this profile to populate its cache.")?;
    let data: Value = serde_json::from_slice(&bytes).map_err(|_| "Unreadable model cache.")?;
    let entries = data["models"].as_array().ok_or("Unsupported cache.")?;
    let models: Vec<_> = entries
        .iter()
        .filter(|m| m["visibility"] == "list")
        .filter_map(|m| m["slug"].as_str())
        .collect();
    Ok(
        json!({"profile":id,"source":"Codex cache","verified":false,"as_of":data["fetched_at"].as_str(),"models":models}),
    )
}
fn run(args: &[&str]) -> Result<Value> {
    match args{
        []|["--help"]=>Ok(json!({"version":env!("CARGO_PKG_VERSION"),"providers":profiles::TYPES,"commands":["connections","tools","signin BIN","profiles KIND","login KIND ID","open KIND ID","remote list","remote check|setup|open|forget ssh|wsl HOST codex|claude|agy PROFILE","terminal wsl DISTRO","terminal ssh HOST","models agy ID","models codex ID","open agy ID MODEL","plan MODEL COUNT","catalog","catalog coding","catalog featured","catalog live","subscriptions","estimate"]})),
        ["remote","list"]=>Ok(json!(remote::saved()?)),
        ["remote",action,target,host,provider,id]=>{
            let profile=remote::Profile::new(target,host,provider,id)?;
            profile.apply(action)?;
            Ok(json!({"profile":profile,"action":action,"verified":matches!(*action,"check"|"setup"),"live_quota":false}))
        }
        ["terminal",target,name]=>{terminal::launch(target,name)?;Ok(json!({"started":true,"target":target}))},
        ["connections"]=>Ok(Value::Array(catalog::MONITORED.iter().zip(profiles::TYPES).map(|(provider,kind)| {
            let installed=executable::executable(kind).is_some();
            json!({"provider":provider,"kind":kind,"installed":installed,"profiles":profiles::list(kind).ok().map(|profiles|profiles.len()),"verified":false})
        }).collect())),
        ["tools"]=>Ok(Value::Array(tools::TOOLS.iter().map(|t|json!({"provider":t.name,"bin":t.bin,"installed":tools::executable(t.bin).is_some(),"guide":t.guide,"login_args":t.args,"steps":t.steps,"check":t.check,"live_quota":false})).collect())),
        ["signin",bin]=>{
            let tool=tools::TOOLS.iter().find(|t|t.bin==*bin).ok_or("Unknown tool. See orbit-cli tools.")?;
            tool.launch()?;
            Ok(json!({"started":true,"verified":false,"provider":tool.name,"check":tool.check}))
        }
        ["estimate"]=>{let mut data=Vec::new();std::io::stdin().take(8193).read_to_end(&mut data).map_err(|_|"Cannot read stdin.")?;if data.len()>8192{return Err("Input exceeds 8 KiB.")}estimate::estimate(&data)},
        ["--version"]=>Ok(json!({"version":env!("CARGO_PKG_VERSION")})),
        ["profiles",kind]=>Ok(json!({"provider":kind,"profiles":profiles::list(kind)?})),
        [action @ ("login"|"open"),kind,id]=>{profiles::launch(kind,id,*action=="login")?;Ok(json!({"started":true,"profile":id,"provider":kind}))},
        ["models","codex",id]=>codex_models(id),
        ["open","agy",id,model]=>{
            if !models(id)?.1.iter().any(|v|v==model){return Err("Model not listed for this profile.")}
            let mut cmd=profiles::command("agy",id,false)?;
            cmd.args(["--no-server","--model",model]);
            #[cfg(windows)]{
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x10);
            }
            cmd.spawn().map_err(|_|"Could not open the profile.")?;
            Ok(json!({"started":true,"profile":id,"model":model}))
        }
        ["models","agy",id]=>Ok(json!({"source":"agy models","profile":id,"models":models(id)?.1})),
        ["plan",model,count]=>plan(model,count.parse().map_err(|_|"Expected a profile count.")?),
        ["catalog","coding"]=>Ok(json!(catalog::MONITORED.iter().chain(catalog::BILLING).collect::<Vec<_>>())),
        ["catalog","featured"]=>Ok(json!(catalog::MONITORED.iter().chain(catalog::BILLING).chain(catalog::MORE_BILLING).collect::<Vec<_>>())),
        ["catalog","live"]=>Ok(json!(catalog::MONITORED)),
        ["catalog"]=>Ok(Value::Array(catalog::CATALOG.iter().flat_map(|(name,tiers)|tiers.iter().map(move|tier|json!({"provider":name,"plan":tier,"monthly_usd_cents":catalog::usd(name,tier,false),"annual_usd_cents":catalog::usd(name,tier,true)}))).collect())),
        ["subscriptions"]=>{
            let path=local::data().ok_or("No data directory.")?.join("Orbit/subscriptions.json");
            let value:Value=match fs::read(path){
                Ok(data)=>serde_json::from_slice(&data).map_err(|_|"Invalid billing file.")?,
                Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(json!([])),
                _=>return Err("Could not read billing file.")
            };
            let rows=value["subscriptions"].as_array().ok_or("Unknown billing format.")?;
            Ok(Value::Array(rows.iter().map(|r|json!({"provider":r["provider"],"plan":r["plan"],"cycle":r["cycle"],"status":r["status"],"currency":r["currency"],"cents":r["cents"]})).collect()))
        }
        _=>Err("Unknown command. Run orbit-cli --help.")
    }
}
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    match run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(value) => println!("{value}"),
        Err(e) => {
            eprintln!("{}", json!({"error":e}));
            std::process::exit(1)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn model_lines() {
        assert_eq!(
            parse_models("Banner\nabc\tName\r\nabc\tName\nx y\tbad"),
            ["abc"]
        );
    }
    #[test]
    fn invalid_count() {
        assert!(run(&["plan", "m", "0"]).is_err());
    }
}
