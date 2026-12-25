//! Read repository keys and Access user count concurrently.
use artifactory_sdk::{Client, Error};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Error> {
    let client = Client::from_env()?;
    let repos = client.repositories();
    let users = client.users();
    let (repositories, users) = tokio::try_join!(repos.list(), users.list())?;
    println!("{} repositories, {} users", repositories.len(), users.len());
    Ok(())
}
