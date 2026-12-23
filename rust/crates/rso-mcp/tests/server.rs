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
        Client::start_with(roots, &[]).await
    }

    async fn start_with(read: &[PathBuf], write: &[PathBuf]) -> Client {
        let (ours, theirs) = tokio::io::duplex(1 << 20);
        let server = rso_mcp::Server::with_roots(read, write).unwrap();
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
async fn lists_its_tools() {
    let mut c = Client::start(&[repo()]).await;
    let r = c.request("tools/list", json!({})).await;
    let mut names: Vec<&str> = r["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            "batch",
            "close_document",
            "execute",
            "inspect_document",
            "list_commands",
            "new_document",
            "open_document",
            "save_document"
        ]
    );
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

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rso-mcp-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

fn json_of(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

#[tokio::test]
async fn edits_a_new_document_and_saves_it_inside_the_write_root() {
    let dir = scratch("edit");
    let mut c = Client::start_with(std::slice::from_ref(&dir), std::slice::from_ref(&dir)).await;
    let (err, text) = c.call("new_document", json!({})).await;
    assert!(!err, "{text}");
    let doc = json_of(&text)["document"].as_str().unwrap().to_string();
    assert!(json_of(&text)["title"].as_str().unwrap().starts_with("Untitled"));

    let (err, text) = c
        .call(
            "execute",
            json!({ "document": doc, "command": ".uno:InsertText", "params": { "Text": "Hello" } }),
        )
        .await;
    assert!(!err, "{text}");
    assert_eq!(json_of(&text)["modified"], true);

    let (err, text) = c
        .call(
            "batch",
            json!({ "document": doc, "commands": [
                { "command": ".uno:InsertPara" },
                { "command": "writer.edit.insert_text", "params": { "Text": "World" } },
                { "command": ".uno:SelectAll" },
                { "command": ".uno:Bold" },
            ] }),
        )
        .await;
    assert!(!err, "{text}");
    assert_eq!(json_of(&text)["results"].as_array().unwrap().len(), 4);

    // A failing batch changes nothing.
    let (err, text) = c
        .call(
            "batch",
            json!({ "document": doc, "commands": [
                { "command": ".uno:InsertText", "params": { "Text": "lost" } },
                { "command": ".uno:MergeCells" },
            ] }),
        )
        .await;
    assert!(err);
    assert!(text.contains("command 2"), "{text}");
    let (_, text) = c
        .call("inspect_document", json!({ "document": doc, "text": true }))
        .await;
    assert_eq!(json_of(&text)["text"], "Hello\nWorld\n");

    // Files are written by save_document only, and only inside the write root.
    let (err, text) = c
        .call(
            "execute",
            json!({ "document": doc, "command": ".uno:SaveAs", "params": { "URL": "/tmp/x.odt" } }),
        )
        .await;
    assert!(err);
    assert!(text.contains("save_document"), "{text}");
    let (err, text) = c
        .call(
            "save_document",
            json!({ "document": doc, "path": "../escape.odt" }),
        )
        .await;
    assert!(err);
    assert!(
        text.contains("outside the folders this server may write"),
        "{text}"
    );
    let (err, text) = c
        .call("save_document", json!({ "document": doc, "path": "hello.odt" }))
        .await;
    assert!(!err, "{text}");
    assert_eq!(json_of(&text)["modified"], false);
    assert!(dir.join("hello.odt").exists());

    let (_, text) = c.call("close_document", json!({ "document": doc })).await;
    assert_eq!(json_of(&text)["unsaved_changes_dropped"], false);
    let (err, _) = c
        .call("execute", json!({ "document": doc, "command": ".uno:GoLeft" }))
        .await;
    assert!(err, "a closed document is gone");

    // It opens again with its text.
    let (err, text) = c.call("open_document", json!({ "path": "hello.odt" })).await;
    assert!(!err, "{text}");
    let doc = json_of(&text)["document"].as_str().unwrap().to_string();
    let (_, text) = c
        .call("inspect_document", json!({ "document": doc, "text": true }))
        .await;
    assert_eq!(json_of(&text)["text"], "Hello\nWorld\n");
    // Saving over its own file is allowed, since that is inside the write root.
    let (err, text) = c.call("save_document", json!({ "document": doc })).await;
    assert!(!err, "{text}");
}

#[tokio::test]
async fn without_a_write_root_nothing_is_saved() {
    let mut c = Client::start(&[repo()]).await;
    let (_, text) = c
        .call(
            "open_document",
            json!({ "path": "test/testgui/data/bvt/find.odt" }),
        )
        .await;
    let doc = json_of(&text)["document"].as_str().unwrap().to_string();
    let (err, text) = c
        .call(
            "execute",
            json!({ "document": doc, "command": ".uno:ExecuteSearch", "params": {
                "SearchItem.SearchString": "OpenOffice", "SearchItem.ReplaceString": "AOO", "SearchItem.Command": 3 } }),
        )
        .await;
    assert!(!err, "{text}");
    assert_eq!(json_of(&text)["result"]["replaced"], 3);
    let (err, text) = c.call("save_document", json!({ "document": doc })).await;
    assert!(err);
    assert!(text.contains("may write"), "{text}");
    let (err, _) = c
        .call(
            "save_document",
            json!({ "document": doc, "path": "/tmp/out.odt" }),
        )
        .await;
    assert!(err);
}
