//! Command state: whether each menu item and button can be used, shows on or off, and what the
//! font and style boxes show, for the selection as it is now.
//!
//! AOO's controllers ask the dispatch framework for a command's state after every change
//! (`SfxStateCache`, `SwTextShell::GetState`). Here a shell keeps a [`StateTracker`], asks it
//! after each command or cursor move, and updates only the controls whose state changed.

use std::collections::HashMap;

use rso_engine::session::Session;
use rso_engine::writer::writer_registry;
use rso_model_core::Value as MV;
use serde_json::{Value, json};

use crate::menus::{TOGGLES, UI_COMMANDS};

/// A command's state.
#[derive(Clone, Debug, PartialEq)]
pub struct CommandState {
    pub enabled: bool,
    /// For toggles: on or off.
    pub checked: Option<bool>,
}

/// What the formatting toolbar's boxes show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoxValues {
    pub style: String,
    pub font: String,
    /// The size in points.
    pub size: f64,
}

/// The properties toggles read, all in one query.
const READ: &[&str] = &[
    "CharWeight",
    "CharPosture",
    "CharUnderline",
    "CharStrikeout",
    "CharOverline",
    "CharShadowed",
    "CharContoured",
    "CharEscapement",
    "ParaAdjust",
    "ParaStyleName",
    "CharFontName",
    "CharHeight",
];

fn props(session: &mut Session) -> Value {
    session
        .run("writer.format.get", &json!({ "Names": READ }))
        .unwrap_or(Value::Null)
}

fn num(v: &Value, name: &str) -> f64 {
    v.get(name).and_then(Value::as_f64).unwrap_or(0.0)
}

fn list_type(session: &Session) -> Option<i64> {
    let c = session.cursor();
    let ctx = session.text().list_context(&c.text, c.point.para)?;
    let MV::Seq(levels) = session.text().numbering_rules(ctx.style.as_deref()) else {
        return None;
    };
    let MV::Struct(level) = levels.get(ctx.level.saturating_sub(1))? else {
        return None;
    };
    level
        .iter()
        .find(|(k, _)| k == "NumberingType")
        .and_then(|(_, v)| v.as_int())
}

/// Whether a toggle shows on, given the selection's properties.
fn checked(id: &str, p: &Value, session: &Session) -> bool {
    match id {
        "writer.format.bold" => num(p, "CharWeight") >= 150.0,
        "writer.format.italic" => num(p, "CharPosture") != 0.0,
        "writer.format.underline" => num(p, "CharUnderline") == 1.0,
        "writer.format.underline_double" => num(p, "CharUnderline") == 2.0,
        "writer.format.strikeout" => num(p, "CharStrikeout") != 0.0,
        "writer.format.overline" => num(p, "CharOverline") != 0.0,
        "writer.format.shadowed" => p["CharShadowed"].as_bool() == Some(true),
        "writer.format.outline" => p["CharContoured"].as_bool() == Some(true),
        "writer.format.superscript" => num(p, "CharEscapement") > 0.0,
        "writer.format.subscript" => num(p, "CharEscapement") < 0.0,
        "writer.format.align_left" => num(p, "ParaAdjust") == 0.0,
        "writer.format.align_right" => num(p, "ParaAdjust") == 1.0,
        "writer.format.justify" => num(p, "ParaAdjust") == 2.0,
        "writer.format.center" => num(p, "ParaAdjust") == 3.0,
        "writer.list.numbering" => list_type(session) == Some(4),
        "writer.list.bullets" => list_type(session) == Some(6),
        "writer.changes.record" => session.text().track_changes(),
        "writer.changes.show" => session.show_changes(),
        _ => false,
    }
}

/// Every command's state now.
pub fn states(session: &mut Session, ids: &[&'static str]) -> HashMap<&'static str, CommandState> {
    let p = props(session);
    let reg = writer_registry();
    ids.iter()
        .map(|&id| {
            let state = if UI_COMMANDS.iter().any(|u| u.id == id) {
                CommandState {
                    enabled: true,
                    checked: None,
                }
            } else {
                CommandState {
                    enabled: reg.is_enabled(id, session).unwrap_or(false),
                    checked: TOGGLES.contains(&id).then(|| checked(id, &p, session)),
                }
            };
            (id, state)
        })
        .collect()
}

/// The formatting toolbar's boxes now.
pub fn box_values(session: &mut Session) -> BoxValues {
    let p = props(session);
    BoxValues {
        style: p["ParaStyleName"].as_str().unwrap_or_default().to_string(),
        font: p["CharFontName"].as_str().unwrap_or_default().to_string(),
        size: num(&p, "CharHeight"),
    }
}

/// Remembers what the controls show and reports only what changed.
#[derive(Default)]
pub struct StateTracker {
    ids: Vec<&'static str>,
    last: HashMap<&'static str, CommandState>,
    boxes: Option<BoxValues>,
}

/// What changed since the last update.
#[derive(Debug, Default, PartialEq)]
pub struct Changes {
    pub commands: Vec<(&'static str, CommandState)>,
    pub boxes: Option<BoxValues>,
}

impl StateTracker {
    /// Tracks the given commands, usually every item of the menus and toolbars.
    pub fn new(mut ids: Vec<&'static str>) -> Self {
        ids.sort_unstable();
        ids.dedup();
        Self {
            ids,
            ..Self::default()
        }
    }

    /// The states that changed since the last call; everything on the first.
    pub fn update(&mut self, session: &mut Session) -> Changes {
        let now = states(session, &self.ids);
        let mut commands: Vec<_> = now
            .iter()
            .filter(|(id, s)| self.last.get(*id) != Some(s))
            .map(|(id, s)| (*id, s.clone()))
            .collect();
        commands.sort_by_key(|(id, _)| *id);
        self.last = now;
        let b = box_values(session);
        let boxes = (self.boxes.as_ref() != Some(&b)).then(|| b.clone());
        self.boxes = Some(b);
        Changes { commands, boxes }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bold_shows_on_after_bold() {
        let mut s = Session::new_text_document();
        let mut t = StateTracker::new(vec!["writer.format.bold", "writer.edit.undo", "app.new"]);
        let first = t.update(&mut s);
        assert_eq!(first.commands.len(), 3);
        assert!(first.boxes.is_some());
        let bold = |c: &Changes| {
            c.commands
                .iter()
                .find(|(id, _)| *id == "writer.format.bold")
                .cloned()
        };
        assert_eq!(bold(&first).unwrap().1.checked, Some(false));
        assert!(t.update(&mut s).commands.is_empty());
        s.run("writer.format.bold", &json!({})).unwrap();
        s.run("writer.edit.insert_text", &json!({ "Text": "x" })).unwrap();
        let next = t.update(&mut s);
        assert_eq!(bold(&next).unwrap().1.checked, Some(true));
        assert!(
            next.commands
                .iter()
                .any(|(id, st)| *id == "writer.edit.undo" && st.enabled)
        );
    }

    #[test]
    fn alignment_and_lists_show_their_state() {
        let mut s = Session::new_text_document();
        s.run("writer.format.center", &json!({})).unwrap();
        s.run("writer.list.numbering", &json!({})).unwrap();
        let st = states(
            &mut s,
            &[
                "writer.format.center",
                "writer.format.align_left",
                "writer.list.numbering",
                "writer.list.bullets",
            ],
        );
        assert_eq!(st["writer.format.center"].checked, Some(true));
        assert_eq!(st["writer.format.align_left"].checked, Some(false));
        assert_eq!(st["writer.list.numbering"].checked, Some(true));
        assert_eq!(st["writer.list.bullets"].checked, Some(false));
    }

    #[test]
    fn boxes_show_the_default_font() {
        let mut s = Session::new_text_document();
        let b = box_values(&mut s);
        assert!(!b.font.is_empty());
        assert!(b.size > 0.0);
        assert!(!b.style.is_empty());
    }
}
