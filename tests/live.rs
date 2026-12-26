//! Opt in with cargo test --locked --test live -- --ignored.
use artifactory_sdk::{ClientConfig, Error, Version};

#[tokio::test]
#[ignore = "requires a configured JFrog instance"]
async fn read_only_inventory() -> Result<(), Error> {
    let client = ClientConfig::default().from_env()?;
    client.ping().await?;
    let version: Version = client.version().decode().await?;
    assert!(!version.version.is_empty());
    let repositories = client.repositories();
    let repos = repositories.list().await?;
    if let Some(repo) = repos.first() {
        repositories.get_v2(&repo.key).send().await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires Access user list privileges and repository v3 support"]
async fn read_only_v2_and_v3() -> Result<(), Error> {
    let client = ClientConfig::default().from_env()?;
    tokio::try_join!(
        client.users().page().query(&[("limit", 1)]).send(),
        client.repositories().list_v3().send()
    )?;
    Ok(())
}
