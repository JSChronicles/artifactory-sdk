//! Read-only JFrog CLI.
use artifactory_sdk::{ClientConfig, Error};
use std::{env, process::ExitCode};

const USAGE: &str = "Usage: artifactory-sdk <ping|version|repositories|repositories-v3>\nSet JFROG_URL and JFROG_ACCESS_TOKEN.";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let mut args = env::args_os().skip(1);
    let arg = args.next();
    let command = match (arg.as_deref().and_then(|a| a.to_str()), args.next()) {
        (Some("--help" | "-h"), None) => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        (Some(c @ ("ping" | "version" | "repositories" | "repositories-v3")), None) => c,
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match run(command).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

async fn run(command: &str) -> Result<(), Error> {
    let client = ClientConfig::default().from_env()?;
    match command {
        "ping" => {
            client.ping().await?;
            println!("OK");
        }
        "version" => println!("{:#}", client.version().send().await?),
        "repositories" => {
            for repo in client.repositories().list().await? {
                println!("{}", repo.key);
            }
        }
        "repositories-v3" => println!("{:#}", client.repositories().list_v3().send().await?),
        _ => unreachable!("validated command"),
    }
    Ok(())
}
