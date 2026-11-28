use rea_client::Client;
use serde_json::{Value, json};
use std::{error::Error, process::ExitCode};

async fn run() -> Result<(), Box<dyn Error>> {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    let machine = args.first().is_some_and(|flag| flag == "--json");
    if machine {
        args.remove(0);
    }
    let parts: Vec<_> = args.iter().map(String::as_str).collect();
    let client = Client::connect().await?;
    let result = match parts.as_slice() {
        ["system", "info"] => serde_json::to_value(client.info().await?)?,
        ["system", "health"] | ["service", "status"] => serde_json::to_value(client.health().await?)?,
        ["system", "version"] => json!({"version":client.version().await?}),
        ["service", "list"] => json!({"service":"rea-core","capabilities":client.capabilities().await?}),
        ["config", "get", key] => json!({"value":client.get(key).await?}),
        ["config", "set", key, value] => { client.set(key,value).await?; json!({"status":"updated"}) }
        ["app", "list"] => {
            let apps: Vec<_> = client.applications().await?.into_iter().map(|(id,uid,allowed)| json!({"id":id,"uid":uid,"status_read":allowed})).collect();
            json!({"applications":apps})
        }
        ["app", "status"] => json!({"id":client.app_status().await?}),
        ["app", operation @ ("grant" | "revoke"), id, action] => {
            client.set_permission(id, action, *operation == "grant").await?;
            json!({"status":"updated"})
        }
        ["audit", "status"] => { let (enabled,sink)=client.audit().await?; json!({"enabled":enabled,"sink":sink}) }
        _ => return Err("usage: rea-mobile [--json] system info|health|version; service list|status; config get KEY|set KEY VALUE; audit status; app list|status|grant ID ACTION|revoke ID ACTION".into()),
    };
    if machine {
        println!("{}", serde_json::to_string(&result)?);
    } else if let Value::Object(fields) = result {
        for (key, value) in fields {
            println!(
                "{}: {}",
                key.replace('_', " "),
                value
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| value.to_string())
            );
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match zruntime::block_on(run()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rea-mobile: {error}");
            ExitCode::FAILURE
        }
    }
}
