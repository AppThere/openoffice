//! New tests for the read-only MCP server, spoken to as a client would over a byte stream.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap()
}

struct Client {
    reader: BufReader<tokio::io::ReadHalf<tokio::io::DuplexStream>>,
    writer: tokio::io::WriteHalf<tokio::io::DuplexStream>,
    next: u64,
}

impl Client {
    async fn start(roots: &[PathBuf]) -> Client {
        let (ours, theirs) = tokio::io::duplex(1 << 20);
        let server = rso_mcp::Server::new(roots).unwrap();
        tokio::spawn(async move {
            let _ = rso_mcp::serve(server, theirs).await;
        });
        let (r, w) = tokio::io::split(ours);
        let mut c = Client {
            reader: BufReader::new(r),
            writer: w,
            next: 1,
        };
        let init = c
            .request(
                "initialize",
                json!({
                    "protocolVersion": "2025-06-18",
                    "capabilities": {},
                    "clientInfo": { "name": "test", "version": "1" }
                }),
            )
            .await;
        assert_eq!(init["serverInfo"]["name"], "rso");
        c.send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .await;
        c
    }

    async fn send(&mut self, v: Value) {
        let mut line = serde_json::to_vec(&v).unwrap();
        line.push(b'\n');
        self.writer.write_all(&line).await.unwrap();
    }

    async fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }))
            .await;
        loop {
            let mut line = String::new();
            assert!(
                self.reader.read_line(&mut line).await.unwrap() > 0,
                "server closed"
            );
            let v: Value = serde_json::from_str(&line).unwrap();
            if v["id"] == json!(id) {
                return v["result"].clone();
            }
        }
    }

    async fn call(&mut self, tool: &str, args: Value) -> (bool, String) {
        let r = self
            .request("tools/call", json!({ "name": tool, "arguments": args }))
            .await;
        let text = r["content"][0]["text"].as_str().unwrap_or_default().to_string();
        (r["isError"] == json!(true), text)
    }
}

#[tokio::test]
async fn lists_its_two_tools() {
    let mut c = Client::start(&[repo()]).await;
    let r = c.request("tools/list", json!({})).await;
    let mut names: Vec<&str> = r["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["inspect_document", "list_commands"]);
}

#[tokio::test]
async fn inspects_a_document_inside_its_root() {
    let mut c = Client::start(&[repo()]).await;
    let (err, text) = c
        .call(
            "inspect_document",
            json!({ "path": "test/testuno/data/uno/sw/CheckCrossReferences.odt", "text": true }),
        )
        .await;
    assert!(!err, "{text}");
    let v: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(v["media_type"], "application/vnd.oasis.opendocument.text");
    assert_eq!(v["counts"]["paragraphs"], 27);
    assert!(
        v["text"]
            .as_str()
            .unwrap()
            .starts_with("Testdokument for direct cross-references:\n")
    );
}

#[tokio::test]
async fn refuses_paths_outside_its_roots() {
    let root = repo().join("test/testuno/data/uno/sw");
    let mut c = Client::start(&[root]).await;
    let (err, text) = c
        .call("inspect_document", json!({ "path": "../../../../../README.md" }))
        .await;
    assert!(err);
    assert!(text.contains("outside the folders"), "{text}");
    let (err, _) = c
        .call("inspect_document", json!({ "path": "CheckCrossReferences.odt" }))
        .await;
    assert!(!err);
}

#[tokio::test]
async fn lists_commands_and_marks_the_ones_that_change_documents() {
    let mut c = Client::start(&[repo()]).await;
    let (err, text) = c.call("list_commands", json!({})).await;
    assert!(!err);
    let v: Value = serde_json::from_str(&text).unwrap();
    let convert = v
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "document.convert")
        .unwrap();
    assert_eq!(convert["mutates"], true);
}

#[test]
fn resolves_relative_paths_from_the_first_root() {
    let root = repo().join("test/testuno/data/uno/sw");
    let s = rso_mcp::Server::new(std::slice::from_ref(&root)).unwrap();
    assert_eq!(
        s.resolve("CheckCrossReferences.odt").unwrap(),
        root.join("CheckCrossReferences.odt")
    );
    assert!(matches!(
        s.resolve("missing.odt"),
        Err(rso_mcp::PathError::Missing(_))
    ));
}
