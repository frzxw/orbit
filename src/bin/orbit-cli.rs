//! JSON interface for local tools. Commands never accept shell fragments.
#[path = "../catalog.rs"]
mod catalog;
#[path = "orbit-cli/estimate.rs"]
mod estimate;
#[path = "../executable.rs"]
mod executable;
#[path = "../inventory.rs"]
mod inventory;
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
use inventory::models;
use serde_json::{Value, json};
use std::{collections::HashSet, env, fs, io::Read};
type Result<T> = std::result::Result<T, &'static str>;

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
fn run(args: &[&str]) -> Result<Value> {
    match args{
        []|["--help"]=>Ok(json!({"version":env!("CARGO_PKG_VERSION"),"providers":profiles::TYPES,"commands":["connections","tools","signin BIN","profiles KIND","login KIND ID","open KIND ID","remote list","remote check|setup|login|pair|open|models|forget ssh|wsl HOST codex|claude|agy PROFILE","terminal wsl DISTRO","terminal ssh HOST","models agy ID","models codex ID","models claude ID","open agy ID MODEL","plan MODEL COUNT","catalog","catalog coding","catalog featured","catalog live","subscriptions","estimate"]})),
        ["remote","list"]=>Ok(json!(remote::saved()?)),
        ["remote",action,target,host,provider,id]=>{
            let profile=remote::Profile::new(target,host,provider,id)?;
            if *action=="models"{
                return Ok(json!({"profile":profile,"models":profile.models()?,"verified":false,"source":match *provider{"codex"=>"Codex cache","claude"=>"Claude settings",_=>"agy models"}}));
            }
            profile.apply(action)?;
            Ok(json!({"profile":profile,"action":action,"verified":matches!(*action,"check"|"setup"|"login"|"pair"),"live_quota":false}))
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
        ["models",kind@("codex"|"claude"),id]=>{
            let (models,date)=inventory::local_list(kind,id)?;
            Ok(json!({"source":if *kind=="codex"{"Codex cache"}else{"Claude settings"},"profile":id,"models":models,"as_of":date,"verified":false}))
        },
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
            Ok(Value::Array(rows.iter().map(|r|json!({"provider":r["provider"],"plan":r["plan"],"cycle":r["cycle"],"status":r["status"],"currency":r["currency"],"cents":r["cents"],"models":r["models"].as_array().cloned().unwrap_or_default()})).collect()))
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
            inventory::parse_models("Banner\nabc\tName\r\nabc\tName\nx y\tbad"),
            ["abc"]
        );
    }
    #[test]
    fn invalid_count() {
        assert!(run(&["plan", "m", "0"]).is_err());
    }
}
