//! New tests (AOO has no unit tests for its dispatch layer). They pin the contract every front end
//! relies on: lookup by id or `.uno:` name, parameter checks, read-only sessions and `describe`.

use rso_engine::{CommandError, CommandSpec, ParamSpec, Registry};
use serde_json::{Value, json};

#[derive(Default)]
struct Doc {
    bold: bool,
    text: String,
}

fn toggle_bold(doc: &mut Doc, _: &Value) -> Result<Value, CommandError> {
    doc.bold = !doc.bold;
    Ok(json!({ "bold": doc.bold }))
}

fn insert_text(doc: &mut Doc, p: &Value) -> Result<Value, CommandError> {
    doc.text.push_str(p["text"].as_str().unwrap_or_default());
    Ok(json!({ "length": doc.text.len() }))
}

fn word_count(doc: &mut Doc, _: &Value) -> Result<Value, CommandError> {
    Ok(json!(doc.text.split_whitespace().count()))
}

fn has_text(doc: &Doc) -> bool {
    !doc.text.is_empty()
}

fn spec(id: &'static str, uno: Option<&'static str>, run: rso_engine::RunFn<Doc>) -> CommandSpec<Doc> {
    CommandSpec {
        id,
        label: id,
        uno,
        location: "Test",
        shortcut: None,
        params: vec![],
        mutates: true,
        enabled: None,
        run,
    }
}

fn registry() -> Registry<Doc> {
    let mut r = Registry::new();
    r.register(CommandSpec {
        shortcut: Some("Ctrl+B"),
        ..spec("format.bold", Some(".uno:Bold"), toggle_bold)
    })
    .unwrap();
    r.register(CommandSpec {
        params: vec![ParamSpec {
            name: "text",
            kind: "string",
            required: true,
            help: "Text to insert",
        }],
        ..spec("edit.insert_text", Some(".uno:InsertText"), insert_text)
    })
    .unwrap();
    r.register(CommandSpec {
        mutates: false,
        enabled: Some(has_text),
        ..spec("tools.word_count", Some(".uno:WordCountDialog"), word_count)
    })
    .unwrap();
    r
}

#[test]
fn finds_commands_by_id_and_uno_name() {
    let r = registry();
    assert_eq!(r.get("format.bold").map(|c| c.id), Some("format.bold"));
    assert_eq!(r.get(".uno:Bold").map(|c| c.id), Some("format.bold"));
    assert!(r.get(".uno:Italic").is_none());
    assert_eq!(r.ids(), ["edit.insert_text", "format.bold", "tools.word_count"]);
}

#[test]
fn rejects_duplicate_ids_and_uno_names() {
    let mut r = registry();
    assert_eq!(
        r.register(spec("format.bold", None, toggle_bold)),
        Err(CommandError::Duplicate("format.bold".into()))
    );
    assert_eq!(
        r.register(spec("format.bold2", Some(".uno:Bold"), toggle_bold)),
        Err(CommandError::Duplicate(".uno:Bold".into()))
    );
}

#[test]
fn executes_by_either_name() {
    let r = registry();
    let mut doc = Doc::default();
    assert_eq!(
        r.execute(".uno:Bold", &mut doc, &json!({})),
        Ok(json!({ "bold": true }))
    );
    assert_eq!(
        r.execute("format.bold", &mut doc, &json!({})),
        Ok(json!({ "bold": false }))
    );
}

#[test]
fn unknown_command_is_an_error() {
    let r = registry();
    let mut doc = Doc::default();
    assert_eq!(
        r.execute("nope", &mut doc, &json!({})),
        Err(CommandError::Unknown("nope".into()))
    );
}

#[test]
fn checks_required_params_and_types() {
    let r = registry();
    let mut doc = Doc::default();
    assert!(matches!(
        r.execute("edit.insert_text", &mut doc, &json!({})),
        Err(CommandError::InvalidParams { .. })
    ));
    assert!(matches!(
        r.execute("edit.insert_text", &mut doc, &json!({ "text": 3 })),
        Err(CommandError::InvalidParams { .. })
    ));
    assert_eq!(
        r.execute("edit.insert_text", &mut doc, &json!({ "text": "hi" })),
        Ok(json!({ "length": 2 }))
    );
}

#[test]
fn disabled_commands_do_not_run() {
    let r = registry();
    let mut doc = Doc::default();
    assert_eq!(r.is_enabled("tools.word_count", &doc), Ok(false));
    assert_eq!(
        r.execute("tools.word_count", &mut doc, &json!({})),
        Err(CommandError::Disabled("tools.word_count".into()))
    );
    doc.text = "two words".into();
    assert_eq!(r.execute("tools.word_count", &mut doc, &json!({})), Ok(json!(2)));
}

#[test]
fn read_only_sessions_refuse_mutating_commands() {
    let mut r = registry();
    r.set_read_only(true);
    let mut doc = Doc {
        text: "a b".into(),
        ..Doc::default()
    };
    assert_eq!(
        r.execute(".uno:Bold", &mut doc, &json!({})),
        Err(CommandError::ReadOnly {
            id: "format.bold".into()
        })
    );
    assert!(!doc.bold);
    assert_eq!(r.execute("tools.word_count", &mut doc, &json!({})), Ok(json!(2)));
}

#[test]
fn describe_lists_every_command_in_id_order() {
    let d = registry().describe();
    let list = d.as_array().expect("an array");
    assert_eq!(list.len(), 3);
    assert_eq!(
        list[1],
        json!({
            "id": "format.bold",
            "label": "format.bold",
            "uno": ".uno:Bold",
            "location": "Test",
            "shortcut": "Ctrl+B",
            "params": [],
            "mutates": true,
        })
    );
    assert_eq!(
        list[0]["params"][0],
        json!({ "name": "text", "kind": "string", "required": true, "help": "Text to insert" })
    );
}

#[test]
fn app_registry_has_version() {
    let r = rso_engine::builtin::app_registry();
    let mut ctx = rso_engine::builtin::AppContext;
    let v = r.execute("app.version", &mut ctx, &json!({})).unwrap();
    assert_eq!(v["name"], "rso");
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
}
