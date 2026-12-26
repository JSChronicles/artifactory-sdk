use artifactory_sdk::{ClientConfig, Error, StatusCode};

use std::{
    io::{Read, Write},
    net::TcpListener,
    thread,
    time::Duration,
};

const TOKEN: &str = "fixture-only";

fn fixture(responses: Vec<&'static str>) -> (String, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!(
        "http://{}/proxy/artifactory/",
        listener.local_addr().unwrap()
    );
    let server = thread::spawn(move || {
        let mut requests = Vec::new();
        for reply in responses {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut data = Vec::new();
            loop {
                let mut buf = [0; 1024];
                let n = stream.read(&mut buf).unwrap();
                assert!(n > 0 && data.len() < 16384);
                data.extend_from_slice(&buf[..n]);
                if let Some(end) = data.windows(4).position(|w| w == b"\r\n\r\n") {
                    let headers = std::str::from_utf8(&data[..end]).unwrap();
                    let length = headers
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length: "))
                        .map(|s| s.parse::<usize>().unwrap())
                        .unwrap_or(0);
                    if data.len() >= end + 4 + length {
                        break;
                    }
                }
            }
            requests.push(String::from_utf8(data).unwrap());
            let (headers, body) = reply.split_once('|').unwrap();
            write!(stream, "HTTP/1.1 {headers}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        }
        requests
    });
    (base, server)
}

#[tokio::test]
async fn config_reuses_settings_without_sharing_credentials() {
    let (url, server) = fixture(vec!["200 OK|{}", "200 OK|{}"]);
    let config = ClientConfig::default().retries(0);
    let bearer = config.bearer(&url, TOKEN).unwrap();
    let basic = config.basic(&url, "a", "b").unwrap();
    for client in [bearer, basic] {
        client
            .request(artifactory_sdk::Method::GET, &["test"])
            .send()
            .await
            .unwrap();
    }
    let requests = server.join().unwrap();
    assert!(requests[0].contains("Bearer fixture-only"));
    assert!(requests[1].contains("Basic YTpi"));
}

#[test]
fn config_validates_credentials_by_mode() {
    let url = "https://example.invalid";
    let config = ClientConfig::default();
    assert!(config.bearer(url, "has spaces").is_err());
    assert!(config.basic(url, "user", "has spaces").is_ok());
    assert!(config.basic(url, "bad:user", TOKEN).is_err());
    assert!(config.basic(url, "user", " ").is_err());
}

#[cfg(all(feature = "repositories", feature = "system"))]
#[tokio::test]
async fn repository_versions_and_auth() {
    let (url, server) = fixture(vec![
        "200 OK|OK",
        r#"200 OK|[{"key":"libs","type":"LOCAL","packageType":"Generic"}]"#,
        "200 OK|{}",
        "200 OK|[]",
        "200 OK|[]",
    ]);
    let client = ClientConfig::default().bearer(&url, TOKEN).unwrap();
    client.ping().await.unwrap();
    let repos = client.repositories();
    assert_eq!(repos.list().await.unwrap()[0].key, "libs");
    repos.get_v2("libs").send().await.unwrap();
    repos
        .list_v3()
        .query(&[("federated", true)])
        .send()
        .await
        .unwrap();
    repos.batch_v3().send().await.unwrap();
    let calls = server.join().unwrap();
    for (call, path) in calls.iter().zip([
        "system/ping",
        "repositories",
        "v2/repositories/libs",
        "v3/repositories?federated=true",
        "v3/repositories/batch",
    ]) {
        assert!(call.starts_with(&format!("GET /proxy/artifactory/api/{path} HTTP/")));
        assert!(call.contains("authorization: Bearer fixture-only"));
    }
}

#[cfg(all(feature = "users", feature = "groups", feature = "permissions"))]
#[tokio::test]
async fn access_pagination_and_writes() {
    let (url, server) = fixture(vec![
        r#"200 OK|{"users":[{"username":"first"}],"cursor":"a+b&"}"#,
        r#"200 OK|{"users":[{"username":"last"}]}"#,
        "204 No Content|",
        "204 No Content|",
    ]);
    let client = ClientConfig::default().basic(&url, "a", "b").unwrap();
    let users = client.users().list().await.unwrap();
    assert_eq!(users[1]["username"], "last");
    let data = serde_json::json!({"description":"example"});
    assert!(
        client
            .groups()
            .update("team #1", &data)
            .send()
            .await
            .unwrap()
            .is_null()
    );
    client
        .permissions()
        .update("read", &data)
        .send()
        .await
        .unwrap();
    let calls = server.join().unwrap();
    assert!(calls[0].contains("authorization: Basic YTpi"));
    assert!(calls[1].starts_with("GET /proxy/access/api/v2/users?limit=1000&cursor=a%2Bb%26 "));
    assert!(calls[2].starts_with("PATCH /proxy/access/api/v2/groups/team%20%231 "));
    assert!(calls[3].starts_with("PUT /proxy/access/api/v2/permissions/read "));
    assert!(calls[3].ends_with(&data.to_string()));
}

#[cfg(feature = "groups")]
#[tokio::test]
async fn rejects_cursor_cycles() {
    let (url, server) = fixture(vec![r#"200 OK|{"groups":[],"cursor":"loop"}"#; 2]);
    let client = ClientConfig::default().bearer(&url, TOKEN).unwrap();
    assert!(matches!(
        client.groups().list().await,
        Err(Error::RepeatedCursor)
    ));
    server.join().unwrap();
}

#[cfg(all(feature = "artifacts", feature = "search"))]
#[tokio::test]
async fn artifacts_and_search() {
    let (url, server) = fixture(vec![
        "201 Created|{}",
        "200 OK|abc",
        "200 OK|{}",
        "200 OK|{}",
    ]);
    let client = ClientConfig::default().bearer(&url, TOKEN).unwrap();
    let artifacts = client.artifacts("libs");
    let path = "dir/test ?.zip";
    artifacts.deploy(path, "abc").send().await.unwrap();
    assert_eq!(
        artifacts
            .download(path)
            .response()
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap(),
        "abc"
    );
    artifacts.info(path).send().await.unwrap();
    client.aql("items.find({})").send().await.unwrap();
    let calls = server.join().unwrap();
    assert!(calls[0].starts_with("PUT /proxy/artifactory/libs/dir/test%20%3F.zip "));
    assert!(calls[0].ends_with("abc"));
    assert!(calls[2].starts_with("GET /proxy/artifactory/api/storage/libs/dir/"));
    assert!(calls[3].starts_with("POST /proxy/artifactory/api/search/aql "));
    assert!(calls[3].ends_with("items.find({})"));
}

#[cfg(all(feature = "users", feature = "system"))]
#[tokio::test]
async fn errors_and_debug_do_not_expose_secrets() {
    let (url, server) = fixture(vec![
        "401 Unauthorized|fixture-only",
        "200 OK|invalid",
        "302 Found|",
    ]);
    let client = ClientConfig::default().bearer(&url, TOKEN).unwrap();
    let request = client.users().get(TOKEN);
    assert!(!format!("{client:?}{request:?}").contains(TOKEN));
    let error = request.send().await.unwrap_err();
    assert!(matches!(error, Error::Http(StatusCode::UNAUTHORIZED)));
    assert!(!format!("{error:?}{error}").contains(TOKEN));
    assert!(matches!(
        client.version().send().await,
        Err(Error::InvalidResponse)
    ));
    assert!(matches!(
        client.version().send().await,
        Err(Error::Http(StatusCode::FOUND))
    ));
    server.join().unwrap();
}

#[test]
fn invalid_urls_fail_locally() {
    for url in [
        "http://example.org",
        "https://user:pw@example.org",
        "https://example.org?secret",
        "file:///tmp",
    ] {
        assert!(ClientConfig::default().bearer(url, TOKEN).is_err());
        assert!(ClientConfig::default().basic(url, "user", TOKEN).is_err());
    }
}

#[cfg(feature = "artifacts")]
#[tokio::test]
async fn invalid_artifact_paths_fail_locally() {
    let client = ClientConfig::default()
        .bearer("https://example.invalid", TOKEN)
        .unwrap();
    for path in ["", "a/../b", "a//b", "a\\b", "/absolute"] {
        assert!(matches!(
            client.artifacts("libs").delete(path).send().await,
            Err(Error::InvalidPath)
        ));
    }
}

#[tokio::test]
async fn invalid_retry_after_does_not_replay_reads() {
    for response in [
        "429 Slow Down\r\nRetry-After: 0\r\nRetry-After: 600|",
        "429 Slow Down\r\nRetry-After: +0|",
    ] {
        let (url, server) = fixture(vec![response]);
        let client = ClientConfig::default()
            .retries(1)
            .bearer(&url, TOKEN)
            .unwrap();
        let error = client
            .request(artifactory_sdk::Method::GET, &["ping"])
            .text()
            .await
            .unwrap_err();
        assert_eq!(error.status(), Some(StatusCode::TOO_MANY_REQUESTS));
        assert_eq!(server.join().unwrap().len(), 1);
    }
}

#[tokio::test]
async fn retry_reads_only_and_redact_api_errors() {
    let (url, server) = fixture(vec![
        "429 Slow Down\r\nRetry-After: 0|",
        "503 Unavailable\r\nRetry-After: Sun, 06 Nov 1994 08:49:37 GMT|",
        "200 OK|OK",
        r#"503 Unavailable|{"errors":[{"status":503,"message":"fixture-only"}]}"#,
    ]);
    let client = ClientConfig::default()
        .retries(2)
        .bearer(&url, TOKEN)
        .unwrap();
    client
        .request(artifactory_sdk::Method::GET, &["ping"])
        .text()
        .await
        .unwrap();
    let error = client
        .request(artifactory_sdk::Method::DELETE, &["bob"])
        .send()
        .await
        .unwrap_err();
    assert_eq!(error.status(), Some(StatusCode::SERVICE_UNAVAILABLE));
    assert!(!format!("{error:?} {error}").contains(TOKEN));
    let Error::Api(details) = error else {
        panic!("missing JFrog details")
    };
    assert_eq!(details.messages(), [TOKEN]);
    let requests = server.join().unwrap();
    assert!(requests[..3].iter().all(|r| r.starts_with("GET ")));
    assert!(requests[3].starts_with("DELETE "));
}

#[cfg(feature = "system")]
#[tokio::test]
async fn long_retry_after_and_invalid_ca() {
    let (url, server) = fixture(vec!["429 Slow Down\r\nRetry-After: 3600|"]);
    assert!(
        ClientConfig::default()
            .root_ca_pem(b"invalid")
            .bearer(&url, TOKEN)
            .is_err()
    );
    let err = ClientConfig::default()
        .bearer(&url, TOKEN)
        .unwrap()
        .ping()
        .await
        .unwrap_err();
    assert_eq!(err.status(), Some(StatusCode::TOO_MANY_REQUESTS));
    server.join().unwrap();
}

#[cfg(all(feature = "groups", feature = "tokens"))]
#[tokio::test]
async fn typed_pagination_and_token_redaction() {
    let (url, server) = fixture(vec![
        r#"200 OK|{"groups":[{"group_name":"build"}],"cursor":"2"}"#,
        r#"200 OK|{"groups":[{"name":"ops"}]}"#,
        r#"200 OK|{"access_token":"fixture-only"}"#,
    ]);
    let client = ClientConfig::default().bearer(&url, TOKEN).unwrap();
    let groups = client
        .groups()
        .list_as::<artifactory_sdk::Group>()
        .await
        .unwrap();
    assert_eq!(groups[0].name, "build");
    assert_eq!(groups[1].name, "ops");
    let token: artifactory_sdk::AccessToken =
        client.refresh_token("secret&1").decode().await.unwrap();
    assert_eq!(token.access_token, TOKEN);
    assert!(!format!("{token:?}").contains(TOKEN));
    let requests = server.join().unwrap();
    assert!(requests[2].ends_with("grant_type=refresh_token&refresh_token=secret%261"));
}

#[cfg(feature = "transfers")]
#[tokio::test]
async fn verified_transfers() {
    const SHA: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    let (url, server) = fixture(vec![
        "200 OK|abc",
        "200 OK|abd",
        "201 Created|{}",
        "201 Created|{}",
    ]);
    let client = ClientConfig::default().bearer(&url, TOKEN).unwrap();
    let files = client.artifacts("libs");
    let mut output = Vec::new();
    assert_eq!(
        files
            .download_verified("file", &mut output, SHA)
            .await
            .unwrap(),
        3
    );
    assert_eq!(output, b"abc");
    assert!(matches!(
        files
            .download_verified("file", &mut tokio::io::sink(), SHA)
            .await,
        Err(Error::ChecksumMismatch)
    ));
    files
        .deploy_by_checksum("file name", SHA)
        .with_properties(&[("ci", "x;y=z")])
        .send()
        .await
        .unwrap();
    files
        .deploy_file("manifest", "Cargo.toml")
        .await
        .unwrap()
        .send()
        .await
        .unwrap();
    let calls = server.join().unwrap();
    assert!(calls[2].starts_with("PUT /proxy/artifactory/libs/file%20name;ci=x%3By%3Dz "));
    assert!(calls[2].contains("x-checksum-deploy: true"));
    assert!(calls[2].contains(SHA));
    use sha2::{Digest, Sha256};
    let manifest = include_str!("../Cargo.toml");
    assert!(calls[3].ends_with(manifest));
    assert!(calls[3].contains(&hex::encode(Sha256::digest(manifest))));
}

#[cfg(all(
    feature = "artifacts",
    feature = "builds",
    feature = "projects",
    feature = "xray",
    feature = "lifecycle"
))]
#[tokio::test]
async fn ordered_bulk_and_routes() {
    let (url, server) = fixture(vec![
        "200 OK|1",
        "404 Missing|",
        "200 OK|3",
        "200 OK|4",
        "200 OK|5",
        "200 OK|6",
    ]);
    let client = ClientConfig::default()
        .min_interval(Duration::from_millis(1))
        .bearer(&url, TOKEN)
        .unwrap();
    let requests = [
        client.artifacts("libs").copy("old/file", "new/file", true),
        client.build_diff("a b", "2", "1"),
        client.project_roles("dev"),
        client.xray_summary(&serde_json::json!({"paths":["libs/file"]})),
        client.release_versions("test"),
        client.artifacts("libs").update_properties(
            "file",
            &serde_json::json!({"stage":null}),
            false,
        ),
    ];
    let results = client.send_all(requests, std::num::NonZeroUsize::MIN).await;
    assert_eq!(results[0].as_ref().unwrap(), 1);
    assert_eq!(
        results[1].as_ref().unwrap_err().status(),
        Some(StatusCode::NOT_FOUND)
    );
    assert_eq!(results[5].as_ref().unwrap(), 6);
    let calls = server.join().unwrap();
    assert!(
        calls[0]
            .starts_with("POST /proxy/artifactory/api/copy/libs/old/file?to=%2Fnew%2Ffile&dry=1 ")
    );
    assert!(calls[1].starts_with("GET /proxy/artifactory/api/build/a%20b/2?diff=1 "));
    assert!(calls[2].starts_with("GET /proxy/access/api/v1/projects/dev/roles "));
    assert!(calls[3].starts_with("POST /proxy/xray/api/v2/summary/artifact "));
    assert!(calls[4].starts_with("GET /proxy/lifecycle/api/v2/release_bundle/records/test "));
    assert!(calls[5].ends_with(r#"{"props":{"stage":null}}"#));
}

#[cfg(all(feature = "artifacts", feature = "builds"))]
#[tokio::test]
async fn storage_metadata_and_build_operations() {
    let (url, server) = fixture(vec![
        r#"200 OK|{"repo":"libs","path":"a;b","size":"123"}"#,
        r#"200 OK|{"files":[{"uri":"/test","size":456,"folder":false}]}"#,
        "204 No Content|",
        "200 OK|{}",
        "204 No Content|",
        "204 No Content|",
    ]);
    let client = ClientConfig::default().bearer(&url, TOKEN).unwrap();
    let files = client.artifacts("libs");
    let info: artifactory_sdk::ArtifactInfo = files.info("a;b").decode().await.unwrap();
    assert_eq!(info.size, Some(123));
    let list: artifactory_sdk::ArtifactList = files.list("", true, false).decode().await.unwrap();
    assert_eq!(list.files[0].size, Some(456));
    client
        .publish_build(&serde_json::json!({"name":"lib","number":"2"}))
        .send()
        .await
        .unwrap();
    client
        .promote_build("lib", "2", &serde_json::json!({"status":"staging"}))
        .send()
        .await
        .unwrap();
    client.rename_build("lib", "new name").send().await.unwrap();
    client
        .delete_builds(&serde_json::json!({"buildName":"lib","buildNumbers":["2"]}))
        .send()
        .await
        .unwrap();
    let calls = server.join().unwrap();
    for (call, route) in calls.iter().zip([
        "GET /proxy/artifactory/api/storage/libs/a%3Bb ",
        "GET /proxy/artifactory/api/storage/libs?list=&deep=1&listFolders=0 ",
        "PUT /proxy/artifactory/api/build ",
        "POST /proxy/artifactory/api/build/promote/lib/2 ",
        "POST /proxy/artifactory/api/build/rename/lib?to=new+name ",
        "POST /proxy/artifactory/api/build/delete ",
    ]) {
        assert!(call.starts_with(route));
    }
}
