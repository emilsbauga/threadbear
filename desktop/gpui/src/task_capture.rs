//! The New task box (⌘N's task, a reply's Save as task) and the one-line
//! capture at the top of the Tasks page. The box is laid out as Linear's new
//! issue box: the title, a description, then a row of chips (list, priority,
//! project, tags, due, kind), each opening a small searchable menu. A project
//! is suggested before anything is picked: the thread's, the Tasks filter's,
//! or one whose name and tasks share a word with the title
//! (`threadbear_core::task_capture`). Suggestions are drawn in violet with a
//! sparkle until they're changed or cleared.

use crate::app::Threadbear;
use crate::highlights::{tipped, tipped_as};
use crate::project_tasks::{priority_color, status_icon};
use crate::style::{self, px};
use crate::task_workspace::{parse_tags, Filter};
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::menu::mac_look;
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, Sizable as _, WindowExt as _};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};
use threadbear_core::project_tasks::{Priority, ProjectTask, Status, WorkKind};
use threadbear_core::task_capture::{
    due_label, guess_project, priority_for_key, rank_choices, suggested_projects, today, DuePreset,
    NaiveDate, ProjectWords, PRIORITY_ROWS,
};

/// One of the chips' menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Picker {
    Priority,
    Project,
    Tags,
    Due,
    Kind,
}

impl Picker {
    /// The letter that opens it with ⌘⇧ while the box has the keyboard.
    fn key(self) -> &'static str {
        match self {
            Self::Priority => "p",
            Self::Project => "o",
            Self::Tags => "l",
            Self::Due => "d",
            Self::Kind => "k",
        }
    }

    fn shortcut(self) -> &'static str {
        match self {
            Self::Priority => "⌘⇧P",
            Self::Project => "⌘⇧O",
            Self::Tags => "⌘⇧L",
            Self::Due => "⌘⇧D",
            Self::Kind => "⌘⇧K",
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Priority => "Set priority…",
            Self::Project => "Search projects…",
            Self::Tags => "Search or add tags…",
            Self::Due => "Set due date…",
            Self::Kind => "Set kind…",
        }
    }

    const ALL: [Self; 5] = [
        Self::Priority,
        Self::Project,
        Self::Tags,
        Self::Due,
        Self::Kind,
    ];
}

/// What a menu line does when picked.
#[derive(Clone, Debug, PartialEq)]
enum Pick {
    Priority(Option<Priority>),
    Project(Option<String>),
    Tag(String),
    NewTag(String),
    Due(Option<DuePreset>),
    Kind(Option<WorkKind>),
}

/// A line in the open menu.
struct Row {
    pick: Pick,
    label: String,
    bold: Option<(usize, usize)>,
    hint: Option<String>,
    checked: bool,
}

/// Why the box chose the project it shows.
#[derive(Clone, Debug, PartialEq)]
enum Suggestion {
    /// The thread it was opened from (or the one open).
    Thread,
    /// The project the Tasks page is filtered to.
    Filter,
    /// A word the title shares with the project and its tasks.
    Words(String),
}

impl Suggestion {
    fn why(&self) -> String {
        match self {
            Self::Thread => "From this thread".to_owned(),
            Self::Filter => "From the Tasks filter".to_owned(),
            Self::Words(word) => format!("Matched “{word}”"),
        }
    }
}

/// Both entry points create a task only. A failed write leaves the title and
/// selections intact so they can be corrected or retried.
pub(crate) struct TaskCapture {
    app: WeakEntity<Threadbear>,
    modal: bool,
    dialog_focus: Option<FocusHandle>,
    pub(crate) input: Entity<InputState>,
    description: Entity<TextareaState>,
    search: Entity<InputState>,
    projects: Vec<String>,
    /// Set while `projects` is the box's own guess, not Mike's pick.
    suggestion: Option<Suggestion>,
    /// Mike changed the project himself: the box stops guessing.
    projects_touched: bool,
    tags: Vec<String>,
    priority: Option<Priority>,
    due: Option<NaiveDate>,
    kind: Option<WorkKind>,
    picker: Option<Picker>,
    highlight: usize,
    /// A menu closed by a click outside it, and when: the click on its own
    /// chip that closed it shouldn't open it again.
    closed_outside: Option<(Picker, Instant)>,
    /// Where each chip was last drawn, for its menu to open under it.
    chip_bounds: Rc<RefCell<HashMap<Picker, Bounds<Pixels>>>>,
    _subs: Vec<Subscription>,
    _keys: Option<Subscription>,
    saving: bool,
    error: Option<String>,
}

impl TaskCapture {
    pub(crate) fn new(
        app: WeakEntity<Threadbear>,
        modal: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let placeholder = if modal {
            "What do you want to come back to?"
        } else {
            "Add a task for later…"
        };
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let description = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(2, 8)
                .placeholder("Add description…")
        });
        let search = cx.new(|cx| InputState::new(window, cx));
        let mut subs = vec![
            cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
                InputEvent::PressEnter { .. } => this.save(window, cx),
                InputEvent::Change => this.title_changed(cx),
                _ => {}
            }),
            cx.subscribe_in(&description, window, |this, _, event, window, cx| {
                if let InputEvent::PressEnter {
                    secondary: true, ..
                } = event
                {
                    this.save(window, cx);
                }
            }),
            cx.subscribe_in(&search, window, |this, _, event, _, cx| {
                if let InputEvent::Change = event {
                    this.highlight = 0;
                    cx.notify();
                }
            }),
        ];
        let keys = modal.then(|| {
            let me = cx.entity().downgrade();
            cx.intercept_keystrokes(move |event, window, cx| {
                let Some(me) = me.upgrade() else { return };
                let key = event.keystroke.clone();
                if me.update(cx, |this, cx| this.key_down(&key, window, cx)) {
                    cx.stop_propagation();
                }
            })
        });
        subs.shrink_to_fit();
        Self {
            app,
            modal,
            dialog_focus: None,
            input,
            description,
            search,
            projects: Vec::new(),
            suggestion: None,
            projects_touched: false,
            tags: Vec::new(),
            priority: None,
            due: None,
            kind: None,
            picker: None,
            highlight: 0,
            closed_outside: None,
            chip_bounds: Rc::default(),
            _subs: subs,
            _keys: keys,
            saving: false,
            error: None,
        }
    }

    /// The box has the keyboard: its dialog holds the focus (a dialog
    /// opened over it doesn't), or its open menu's search field does.
    fn has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.dialog_focus
            .as_ref()
            .is_some_and(|f| f.contains_focused(window, cx))
            || (self.picker.is_some() && self.search.read(cx).focus_handle(cx).is_focused(window))
    }

    /// A key pressed anywhere while the box is open, before the text fields
    /// and the dialog hear it. True means it was the box's.
    fn key_down(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.modal || self.saving || !self.has_keyboard(window, cx) {
            return false;
        }
        let m = &key.modifiers;
        let plain = !m.platform && !m.control && !m.alt && !m.shift && !m.function;
        if let Some(picker) = self.picker {
            match key.key.as_str() {
                "escape" if plain => {
                    self.close_picker(window, cx);
                    return true;
                }
                "up" | "down" if plain => {
                    let rows = self.rows(cx).len();
                    if rows > 0 {
                        self.highlight = if key.key == "up" {
                            (self.highlight + rows - 1) % rows
                        } else {
                            (self.highlight + 1) % rows
                        };
                        cx.notify();
                    }
                    return true;
                }
                "enter" if plain => {
                    if let Some(row) = self.rows(cx).into_iter().nth(self.highlight) {
                        self.choose(row.pick, window, cx);
                    } else if picker == Picker::Tags {
                        self.close_picker(window, cx);
                    }
                    return true;
                }
                k if plain && picker == Picker::Priority => {
                    if let Some(priority) = priority_for_key(k) {
                        self.choose(Pick::Priority(priority), window, cx);
                        return true;
                    }
                }
                _ => {}
            }
        }
        if m.platform && m.shift && !m.alt && !m.control {
            if let Some(picker) = Picker::ALL.into_iter().find(|p| p.key() == key.key) {
                self.open_picker(picker, window, cx);
                return true;
            }
        }
        if m.platform && !m.shift && !m.alt && !m.control && key.key == "enter" {
            self.save(window, cx);
            return true;
        }
        false
    }

    fn open_picker(&mut self, picker: Picker, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        self.picker = Some(picker);
        self.highlight = 0;
        self.closed_outside = None;
        self.search.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.set_placeholder(picker.placeholder(), window, cx);
            s.focus(window, cx);
        });
        crate::web_panels::keyboard_to_app(window);
        cx.notify();
    }

    fn close_picker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.picker = None;
        self.input.update(cx, |s, cx| s.focus(window, cx));
        crate::web_panels::keyboard_to_app(window);
        cx.notify();
    }

    fn toggle_picker(&mut self, picker: Picker, window: &mut Window, cx: &mut Context<Self>) {
        let just_closed = self
            .closed_outside
            .take()
            .is_some_and(|(p, at)| p == picker && at.elapsed() < Duration::from_millis(400));
        if self.picker == Some(picker) {
            self.close_picker(window, cx);
        } else if !just_closed {
            self.open_picker(picker, window, cx);
        }
    }

    /// The open menu's lines for what's typed in its search field.
    fn rows(&self, cx: &App) -> Vec<Row> {
        let Some(picker) = self.picker else {
            return Vec::new();
        };
        let query = self.search.read(cx).value().trim().to_owned();
        let ranked = |labels: &[String]| {
            let titles: Vec<&str> = labels.iter().map(String::as_str).collect();
            rank_choices(&query, &titles)
        };
        match picker {
            Picker::Priority => {
                let labels: Vec<String> = PRIORITY_ROWS
                    .iter()
                    .map(|(p, _)| p.map_or("No priority", |p| p.label()).to_owned())
                    .collect();
                ranked(&labels)
                    .into_iter()
                    .map(|(i, bold)| Row {
                        pick: Pick::Priority(PRIORITY_ROWS[i].0),
                        label: labels[i].clone(),
                        bold,
                        hint: Some(PRIORITY_ROWS[i].1.to_owned()),
                        checked: self.priority == PRIORITY_ROWS[i].0,
                    })
                    .collect()
            }
            Picker::Project => {
                let Some(app) = self.app.upgrade() else {
                    return Vec::new();
                };
                let app = app.read(cx);
                // The picked (or suggested) ones first, then the rest in the
                // sidebar's order.
                let mut ids: Vec<String> = self.projects.clone();
                ids.extend(
                    app.projects
                        .list
                        .iter()
                        .filter(|p| !p.archived && !self.projects.contains(&p.id))
                        .map(|p| p.id.clone()),
                );
                let labels: Vec<String> = ids
                    .iter()
                    .map(|id| {
                        app.project(id)
                            .map_or_else(|| id.clone(), |p| p.title.clone())
                    })
                    .collect();
                let mut rows: Vec<Row> = Vec::new();
                if query.is_empty() && !self.projects.is_empty() {
                    rows.push(Row {
                        pick: Pick::Project(None),
                        label: "No project".to_owned(),
                        bold: None,
                        hint: None,
                        checked: false,
                    });
                }
                rows.extend(ranked(&labels).into_iter().map(|(i, bold)| {
                    Row {
                        pick: Pick::Project(Some(ids[i].clone())),
                        label: labels[i].clone(),
                        bold,
                        hint: (self.suggestion.is_some() && self.projects.contains(&ids[i]))
                            .then(|| "✦ Suggested".to_owned()),
                        checked: self.suggestion.is_none() && self.projects.contains(&ids[i]),
                    }
                }));
                rows
            }
            Picker::Tags => {
                let known = self.known_tags(cx);
                let mut rows = Vec::new();
                if !query.is_empty() && !known.iter().any(|t| t.eq_ignore_ascii_case(&query)) {
                    rows.push(Row {
                        pick: Pick::NewTag(query.clone()),
                        label: format!("Add tag “{query}”"),
                        bold: None,
                        hint: None,
                        checked: false,
                    });
                }
                rows.extend(ranked(&known).into_iter().map(|(i, bold)| Row {
                    pick: Pick::Tag(known[i].clone()),
                    label: known[i].clone(),
                    bold,
                    hint: None,
                    checked: self.tags.contains(&known[i]),
                }));
                rows
            }
            Picker::Due => {
                let now = today();
                let mut picks: Vec<Option<DuePreset>> = Vec::new();
                if self.due.is_some() {
                    picks.push(None);
                }
                picks.extend(DuePreset::ALL.map(Some));
                let labels: Vec<String> = picks
                    .iter()
                    .map(|p| p.map_or("No due date", DuePreset::label).to_owned())
                    .collect();
                ranked(&labels)
                    .into_iter()
                    .map(|(i, bold)| Row {
                        pick: Pick::Due(picks[i]),
                        label: labels[i].clone(),
                        bold,
                        hint: picks[i].map(|p| p.date(now).format("%a %-d %b").to_string()),
                        checked: picks[i].is_some_and(|p| self.due == Some(p.date(now))),
                    })
                    .collect()
            }
            Picker::Kind => {
                let mut picks: Vec<Option<WorkKind>> = Vec::new();
                if self.kind.is_some() {
                    picks.push(None);
                }
                picks.extend(WorkKind::ALL.map(Some));
                let labels: Vec<String> = picks
                    .iter()
                    .map(|k| k.map_or("No kind", WorkKind::label).to_owned())
                    .collect();
                ranked(&labels)
                    .into_iter()
                    .map(|(i, bold)| Row {
                        pick: Pick::Kind(picks[i]),
                        label: labels[i].clone(),
                        bold,
                        hint: None,
                        checked: picks[i].is_some() && self.kind == picks[i],
                    })
                    .collect()
            }
        }
    }

    /// Every tag on a task, the box's own picks first, each once.
    fn known_tags(&self, cx: &App) -> Vec<String> {
        let mut tags = self.tags.clone();
        if let Some(app) = self.app.upgrade() {
            for task in app.read(cx).tasks.by_project.values().flatten() {
                for tag in &task.tags {
                    if !tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                        tags.push(tag.clone());
                    }
                }
            }
        }
        tags
    }

    fn choose(&mut self, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        match pick {
            Pick::Priority(p) => self.priority = p,
            Pick::Project(None) => {
                self.projects.clear();
                self.suggestion = None;
                self.projects_touched = true;
            }
            Pick::Project(Some(id)) => {
                // A pick replaces a suggestion; after that, picks add up.
                if self.suggestion.take().is_some() {
                    self.projects = vec![id];
                } else if self.projects.contains(&id) {
                    self.projects.retain(|p| p != &id);
                } else {
                    self.projects.push(id);
                }
                self.projects_touched = true;
            }
            Pick::Tag(tag) | Pick::NewTag(tag) => {
                if self.tags.contains(&tag) {
                    self.tags.retain(|t| t != &tag);
                } else {
                    self.tags.push(tag);
                }
                // Tags stay open for the next one.
                self.highlight = 0;
                self.search.update(cx, |s, cx| s.set_value("", window, cx));
                cx.notify();
                return;
            }
            Pick::Due(preset) => self.due = preset.map(|p| p.date(today())),
            Pick::Kind(kind) => self.kind = kind,
        }
        self.close_picker(window, cx);
    }

    fn clear_suggestion(&mut self, cx: &mut Context<Self>) {
        self.projects.clear();
        self.suggestion = None;
        self.projects_touched = true;
        cx.notify();
    }

    /// Sets what the box starts with: the title (the full text goes in the
    /// description when it doesn't fit) and the projects it suggests.
    pub(crate) fn prefill(
        &mut self,
        text: &str,
        projects: Vec<String>,
        suggestion: Option<&'static str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !projects.is_empty() {
            self.projects = projects;
            self.suggestion = Some(match suggestion {
                Some("filter") => Suggestion::Filter,
                _ => Suggestion::Thread,
            });
        }
        if !text.is_empty() {
            let title = suggestion_title(text);
            if text != title {
                self.description
                    .update(cx, |d, cx| d.set_value(text.to_owned(), window, cx));
            }
            self.input
                .update(cx, |input, cx| input.set_value(title, window, cx));
        }
        // The app is mid-update while it opens the box, so the guess, which
        // reads its projects and tasks, waits until that's done.
        cx.spawn(async move |this, cx| {
            this.update(cx, |this, cx| this.title_changed(cx)).ok();
        })
        .detach();
    }

    /// Guesses a project from the title's words while Mike hasn't picked one
    /// and the box had none from where it was opened.
    fn title_changed(&mut self, cx: &mut Context<Self>) {
        if !self.modal {
            // The page's box swaps its end between the shortcut and Save.
            cx.notify();
            return;
        }
        if self.projects_touched
            || matches!(
                self.suggestion,
                Some(Suggestion::Thread | Suggestion::Filter)
            )
        {
            return;
        }
        let Some(app) = self.app.upgrade() else {
            return;
        };
        let title = self.input.read(cx).value().to_string();
        let guess = {
            let app = app.read(cx);
            let live: Vec<_> = app.projects.list.iter().filter(|p| !p.archived).collect();
            let words: Vec<ProjectWords<'_>> = live
                .iter()
                .map(|p| ProjectWords {
                    id: &p.id,
                    title: &p.title,
                    tasks: app
                        .tasks_for(&p.id)
                        .iter()
                        .rev()
                        .take(80)
                        .flat_map(|t| {
                            std::iter::once(t.title.as_str())
                                .chain(t.tags.iter().map(String::as_str))
                        })
                        .collect(),
                })
                .collect();
            guess_project(&title, &words)
        };
        match guess {
            Some((id, word)) => {
                self.projects = vec![id];
                self.suggestion = Some(Suggestion::Words(word));
            }
            None if self.suggestion.is_some() => {
                self.projects.clear();
                self.suggestion = None;
            }
            None => return,
        }
        cx.notify();
    }

    pub(crate) fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.input.read(cx).value().trim().to_owned();
        if self.saving || title.is_empty() {
            return;
        }
        let Some(app) = self.app.upgrade() else {
            return;
        };
        if !app.read(cx).task_workspace_on() {
            return;
        }
        let mut projects = self.projects.clone();
        let mut tags = self.tags.clone();
        if !self.modal {
            match &app.read(cx).tasks.page.filter {
                Filter::Project(id) => projects.push(id.clone()),
                Filter::Tag(tag) => tags.push(tag.clone()),
                _ => {}
            }
        }
        let tags = parse_tags(&tags.join(","));
        let mut params = json!({"title":title,"list":"Backlog","projectIds":projects,"tags":tags});
        let details = self.description.read(cx).value().trim().to_owned();
        if self.modal && !details.is_empty() {
            params["details"] = json!(details);
        }
        if let Some(p) = self.priority {
            params["priority"] = json!(p.wire());
        }
        if let Some(k) = self.kind {
            params["kind"] = json!(k.wire());
        }
        if let Some(due) = self.due {
            params["due"] = json!(due.format("%Y-%m-%d").to_string());
        }
        let going = crate::call_action(app.read(cx).client.clone(), "tasks.create", params);
        self.saving = true;
        self.picker = None;
        self.error = None;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let result = going.await;
            this.update_in(cx, |this, window, cx| {
                this.saving = false;
                match result {
                    Ok(value) => {
                        this.input.update(cx, |s, cx| s.set_value("", window, cx));
                        app.update(cx, |app, cx| {
                            if let Ok(task) =
                                serde_json::from_value::<ProjectTask>(value["task"].clone())
                            {
                                app.replace_task_if_newer(task.clone());
                                if !this.modal {
                                    app.tasks.page.collapsed.remove("status:Backlog");
                                    if !app.tasks.page.filter.matches(&task, app.task_status(&task))
                                    {
                                        app.tasks.page.filter = Filter::All;
                                    }
                                    app.open_workspace_task(&task.id, window, cx);
                                }
                            }
                            app.flash_done("Saved to Backlog", cx);
                            cx.notify();
                        });
                        // A second dialog can open above this one during the save.
                        if this
                            .dialog_focus
                            .as_ref()
                            .is_some_and(|focus| focus.contains_focused(window, cx))
                        {
                            window.close_dialog(cx);
                        } else if this.modal {
                            // The covered form stays open as a fresh capture.
                            this.projects.clear();
                            this.suggestion = None;
                            this.projects_touched = false;
                            this.tags.clear();
                            this.priority = None;
                            this.due = None;
                            this.kind = None;
                            this.description
                                .update(cx, |s, cx| s.set_value("", window, cx));
                        }
                    }
                    Err(error) => this.error = Some(error.message),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// What a menu line does, as its tooltip.
fn row_tip(row: &Row) -> String {
    match &row.pick {
        Pick::Priority(Some(p)) => format!("Set priority to {}", p.label()),
        Pick::Priority(None) => "Remove the priority".to_owned(),
        Pick::Project(Some(_)) => format!("Toggle {}", row.label),
        Pick::Project(None) => "Remove all projects".to_owned(),
        Pick::Tag(tag) => format!("Toggle the {tag} tag"),
        Pick::NewTag(tag) => format!("Add the {tag} tag"),
        Pick::Due(Some(p)) => format!("Due {}", p.label().to_lowercase()),
        Pick::Due(None) => "Remove the due date".to_owned(),
        Pick::Kind(Some(k)) => format!("Mark as {}", k.label().to_lowercase()),
        Pick::Kind(None) => "Remove the kind".to_owned(),
    }
}

/// How a chip is drawn: with something picked, with nothing (dashed and
/// quiet), or with the box's own suggestion (violet).
#[derive(Clone, Copy, PartialEq, Eq)]
enum ChipLook {
    Plain,
    Empty,
    Suggested,
}

impl ChipLook {
    fn empty_if(empty: bool) -> Self {
        if empty {
            Self::Empty
        } else {
            Self::Plain
        }
    }
}

/// Violet for what the box suggested itself.
fn suggested_tint(alpha: f32) -> Hsla {
    hsla(262. / 360., 0.62, 0.72, alpha)
}

impl TaskCapture {
    /// A chip in the row: its icon, its words, and the box it sits in, drawn
    /// quiet (dashed) when it has nothing picked and violet when suggested.
    fn chip(
        &self,
        picker: Option<Picker>,
        id: &'static str,
        icon: AnyElement,
        label: String,
        look: ChipLook,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let open = picker.is_some() && self.picker == picker;
        let hover = style::hover_fill(cx);
        let mut el = h_flex()
            .id(id)
            .relative()
            .flex_none()
            .gap(px(6.))
            .px(px(8.))
            .py(px(4.))
            .rounded(px(6.))
            .border_1()
            .text_size(px(style::size::DETAIL))
            .child(icon)
            .child(div().max_w(px(200.)).truncate().child(label));
        el = if look == ChipLook::Suggested {
            el.bg(suggested_tint(0.14))
                .border_color(suggested_tint(0.55))
                .text_color(suggested_tint(1.))
        } else if look == ChipLook::Empty {
            el.border_dashed()
                .border_color(style::hairline(cx))
                .text_color(style::faint_text(cx))
        } else {
            el.bg(style::chip_fill(cx))
                .border_color(style::hairline(cx))
        };
        if open {
            el = el.border_color(style::control_accent(cx));
        }
        if let Some(picker) = picker {
            let bounds = self.chip_bounds.clone();
            el = el
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(
                    canvas(
                        move |b, _, _| {
                            bounds.borrow_mut().insert(picker, b);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.toggle_picker(picker, window, cx)
                }));
        }
        el
    }

    fn render_chips(&self, cx: &mut Context<Self>) -> Div {
        let faint = style::faint_text(cx);
        let app = self.app.upgrade();
        let mut row = h_flex().w_full().flex_wrap().gap(px(6.));
        row = row.child(tipped(
            self.chip(
                None,
                "task-capture-list",
                status_icon(Status::Todo, cx),
                "Backlog".to_owned(),
                ChipLook::Plain,
                cx,
            ),
            "New tasks start in Backlog",
        ));
        let (icon, label) = match self.priority {
            Some(p) => (
                crate::icons::symbol(p.symbol())
                    .with_size(px(12.))
                    .text_color(priority_color(p, cx)),
                p.label().to_owned(),
            ),
            None => (
                crate::icons::symbol("ellipsis")
                    .with_size(px(12.))
                    .text_color(faint),
                "Priority".to_owned(),
            ),
        };
        row = row.child(tipped(
            self.chip(
                Some(Picker::Priority),
                "task-capture-priority",
                icon.into_any_element(),
                label,
                ChipLook::empty_if(self.priority.is_none()),
                cx,
            ),
            "Set priority",
        ));
        let first = self.projects.first().cloned();
        let (icon, label) = match (&first, app.as_ref()) {
            (Some(id), Some(app)) => {
                let app = app.read(cx);
                let project = app.project(id);
                let title = project.map_or_else(|| id.clone(), |p| p.title.clone());
                let more = self.projects.len().saturating_sub(1);
                (
                    crate::projects::project_icon(project, &title, 14., cx),
                    if more > 0 {
                        format!("{title} +{more}")
                    } else {
                        title
                    },
                )
            }
            _ => (
                crate::icons::symbol("folder")
                    .with_size(px(12.))
                    .text_color(faint)
                    .into_any_element(),
                "Project".to_owned(),
            ),
        };
        let suggested = self.suggestion.is_some() && first.is_some();
        let mut project = self.chip(
            Some(Picker::Project),
            "task-capture-project",
            icon,
            label,
            if suggested {
                ChipLook::Suggested
            } else if first.is_none() {
                ChipLook::Empty
            } else {
                ChipLook::Plain
            },
            cx,
        );
        if suggested {
            project = project
                .child(crate::icons::symbol("sparkles").with_size(px(11.)))
                .child(
                    tipped(
                        div()
                            .id("task-capture-clear-project")
                            .flex_none()
                            .rounded(px(4.))
                            .px(px(2.))
                            .cursor_pointer()
                            .child(crate::icons::symbol("xmark").with_size(px(10.))),
                        "Clear the suggested project",
                    )
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.clear_suggestion(cx);
                    })),
                );
        }
        row = row.child(tipped(project, "Choose projects for this task"));
        let tags = if self.tags.is_empty() {
            "Tags".to_owned()
        } else {
            self.tags.join(", ")
        };
        row = row.child(tipped(
            self.chip(
                Some(Picker::Tags),
                "task-capture-tags",
                crate::icons::symbol("number")
                    .with_size(px(12.))
                    .text_color(faint)
                    .into_any_element(),
                tags,
                ChipLook::empty_if(self.tags.is_empty()),
                cx,
            ),
            "Add tags",
        ));
        row = row.child(tipped(
            self.chip(
                Some(Picker::Due),
                "task-capture-due",
                crate::icons::symbol("calendar")
                    .with_size(px(12.))
                    .text_color(faint)
                    .into_any_element(),
                self.due
                    .map_or_else(|| "Due".to_owned(), |d| due_label(d, today())),
                ChipLook::empty_if(self.due.is_none()),
                cx,
            ),
            "Set a due date",
        ));
        let (icon, label) = match self.kind {
            Some(k) => (crate::icons::symbol(k.symbol()), k.label().to_owned()),
            None => (crate::icons::symbol("tag"), "Kind".to_owned()),
        };
        row.child(tipped(
            self.chip(
                Some(Picker::Kind),
                "task-capture-kind",
                icon.with_size(px(12.)).text_color(faint).into_any_element(),
                label,
                ChipLook::empty_if(self.kind.is_none()),
                cx,
            ),
            "Mark as a feature, bug or chore",
        ))
    }

    fn render_picker(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let picker = self.picker?;
        let at = *self.chip_bounds.borrow().get(&picker)?;
        let look = mac_look::colors(cx);
        let rows = self.rows(cx);
        let highlight = self.highlight.min(rows.len().saturating_sub(1));
        let mut list = v_flex()
            .id("task-capture-menu-rows")
            .max_h(px(260.))
            .overflow_y_scroll();
        if rows.is_empty() {
            list = list.child(
                div()
                    .px(px(12.))
                    .py(px(6.))
                    .text_size(mac_look::TEXT_SIZE)
                    .text_color(look.icon)
                    .child(if picker == Picker::Tags {
                        "Type a tag and press Return"
                    } else {
                        "Nothing matches"
                    }),
            );
        }
        for (i, row) in rows.into_iter().enumerate() {
            let icon: Option<AnyElement> = match &row.pick {
                Pick::Priority(Some(p)) => Some(
                    crate::icons::symbol(p.symbol())
                        .with_size(px(12.))
                        .text_color(priority_color(*p, cx))
                        .into_any_element(),
                ),
                Pick::Project(Some(id)) => self.app.upgrade().map(|app| {
                    let app = app.read(cx);
                    crate::projects::project_icon(app.project(id), &row.label, 14., cx)
                }),
                Pick::Kind(Some(k)) => Some(
                    crate::icons::symbol(k.symbol())
                        .with_size(px(12.))
                        .into_any_element(),
                ),
                Pick::Tag(_) | Pick::NewTag(_) => Some(
                    crate::icons::symbol("number")
                        .with_size(px(12.))
                        .into_any_element(),
                ),
                Pick::Due(Some(_)) => Some(
                    crate::icons::symbol("calendar")
                        .with_size(px(12.))
                        .into_any_element(),
                ),
                _ => None,
            };
            let label: AnyElement = match row.bold {
                Some((from, to)) => StyledText::new(row.label.clone())
                    .with_highlights([(
                        from..to,
                        HighlightStyle {
                            font_weight: Some(FontWeight::BOLD),
                            ..Default::default()
                        },
                    )])
                    .into_any_element(),
                None => row.label.clone().into_any_element(),
            };
            let pick = row.pick.clone();
            let tip = row_tip(&row);
            list = list.child(tipped_as(
                h_flex()
                    .id(SharedString::from(format!("task-capture-pick-{i}")))
                    .role(Role::MenuItem)
                    .min_h(mac_look::ROW_HEIGHT)
                    .px(px(10.))
                    .gap(px(8.))
                    .rounded(mac_look::ROW_RADIUS)
                    .text_size(mac_look::TEXT_SIZE)
                    .cursor_pointer()
                    .when(i == highlight, |s| {
                        s.bg(look.highlight).text_color(look.highlight_label)
                    })
                    .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| {
                        if this.highlight != i {
                            this.highlight = i;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.choose(pick.clone(), window, cx)
                    }))
                    .child(
                        div()
                            .flex_none()
                            .w(px(16.))
                            .flex()
                            .justify_center()
                            .children(icon),
                    )
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    .children(row.hint.map(|hint| {
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(if hint.starts_with('✦') {
                                suggested_tint(1.)
                            } else {
                                look.icon
                            })
                            .child(hint)
                    }))
                    .when(row.checked, |s| s.child(style::menu::tick(cx))),
                tip,
                Role::MenuItem,
            ));
        }
        let width = if picker == Picker::Project {
            300.
        } else {
            250.
        };
        let panel = v_flex()
            .id("task-capture-menu")
            .occlude()
            .w(px(width))
            .p(mac_look::PADDING)
            .rounded(mac_look::RADIUS)
            .bg(look.background)
            .text_color(look.label)
            .border_1()
            .border_color(look.edge)
            .shadow(mac_look::shadow(cx))
            .on_mouse_down_out(cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                if this.picker == Some(picker) {
                    this.picker = None;
                    this.closed_outside = Some((picker, Instant::now()));
                    cx.notify();
                }
            }))
            .child(
                div()
                    .pb(px(4.))
                    .mb(px(4.))
                    .border_b_1()
                    .border_color(look.separator)
                    .child(Input::new(&self.search).small().appearance(false)),
            )
            .child(list);
        let _ = window;
        Some(
            deferred(
                anchored()
                    .position(point(at.origin.x, at.origin.y + at.size.height + px(4.)))
                    .snap_to_window_with_margin(px(8.))
                    .child(panel),
            )
            // Over the dialog, which draws at 10 and up (one more per open dialog).
            .with_priority(100)
            .into_any_element(),
        )
    }
}

impl Render for TaskCapture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hover = style::hover_fill(cx);
        let title = tipped_as(
            div().id("task-capture-title").min_w_0().flex_1(),
            "Type a task and press Return to save to Backlog",
            Role::GenericContainer,
        )
        .child(Input::new(&self.input).disabled(self.saving));
        let save = |label: &'static str, cx: &mut Context<Self>| {
            tipped(
                div()
                    .id("task-capture-save")
                    .flex_none()
                    .rounded(px(6.))
                    .px(px(12.))
                    .py(px(6.))
                    .cursor_pointer()
                    .bg(style::sidebar_selected(cx))
                    .hover(move |s| s.bg(hover))
                    .text_size(px(style::size::LABEL))
                    .child(label),
                "Save to Backlog without starting a thread",
            )
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.save(window, cx)))
        };
        if !self.modal {
            // The page's box saves on Return, so until something is typed its
            // end offers the full form.
            let typed = !self.input.read(cx).value().trim().is_empty();
            let end = if !typed && !self.saving {
                let key = self.app.upgrade().and_then(|app| {
                    app.read(cx)
                        .shortcut_display(threadbear_core::shortcuts::ShortcutCommand::NewTask)
                });
                tipped(
                    div()
                        .id("new-workspace-task")
                        .flex_none()
                        .rounded(px(6.))
                        .px(px(8.))
                        .py(px(6.))
                        .bg(style::chip_fill(cx))
                        .cursor_pointer()
                        .hover(move |s| s.bg(hover))
                        .text_size(px(style::size::DETAIL))
                        .text_color(style::secondary_text(cx))
                        .child(key.unwrap_or_else(|| "+".to_owned())),
                    "New task from anywhere",
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    if let Some(app) = this.app.upgrade() {
                        app.update(cx, |app, cx| app.open_task_capture(window, cx));
                    }
                }))
            } else {
                save(if self.saving { "Saving…" } else { "Save ↵" }, cx)
            };
            return v_flex()
                .w_full()
                .gap(px(10.))
                .child(h_flex().w_full().gap(px(8.)).child(title).child(end))
                .when_some(self.error.clone(), |el, error| {
                    el.child(div().text_color(cx.theme().danger).child(error))
                })
                .into_any_element();
        }
        let hint: AnyElement = match &self.suggestion {
            Some(why) if !self.projects.is_empty() => h_flex()
                .gap(px(5.))
                .text_color(suggested_tint(1.))
                .child(crate::icons::symbol("sparkles").with_size(px(11.)))
                .child(why.why())
                .into_any_element(),
            _ => div()
                .child(format!(
                    "{} priority · {} project · {} tags",
                    Picker::Priority.shortcut(),
                    Picker::Project.shortcut(),
                    Picker::Tags.shortcut()
                ))
                .into_any_element(),
        };
        v_flex()
            .w_full()
            .gap(px(10.))
            .child(
                div()
                    .text_size(px(style::size::DETAIL))
                    .text_color(style::secondary_text(cx))
                    .child("New task"),
            )
            .child(h_flex().w_full().child(title))
            .child(
                tipped_as(
                    div().id("task-capture-description").w_full(),
                    "Optional. ⌘Return saves",
                    Role::GenericContainer,
                )
                .child(Textarea::new(&self.description).disabled(self.saving)),
            )
            .child(self.render_chips(cx))
            .child(
                h_flex()
                    .w_full()
                    .gap(px(8.))
                    .pt(px(8.))
                    .border_t_1()
                    .border_color(style::hairline(cx))
                    .text_size(px(style::size::DETAIL))
                    .text_color(style::faint_text(cx))
                    .child(div().flex_1().min_w_0().truncate().child(hint))
                    .child(save(
                        if self.saving {
                            "Saving…"
                        } else {
                            "Save task ↵"
                        },
                        cx,
                    )),
            )
            .when_some(self.error.clone(), |el, error| {
                el.child(div().text_color(cx.theme().danger).child(error))
            })
            .children(self.render_picker(window, cx))
            .into_any_element()
    }
}

// Task titles have an 80 UTF-16 unit limit on the runner. The complete
// suggestion goes into details when it is longer than the editable title.
fn suggestion_title(text: &str) -> String {
    let mut units = 0;
    text.chars()
        .take_while(|c| {
            units += c.len_utf16();
            units <= 80
        })
        .collect::<String>()
        .trim_end()
        .to_string()
}

impl Threadbear {
    pub(crate) fn capture_follow_up(
        &mut self,
        thread_id: &str,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(thread) = self.threads.get(thread_id).filter(|t| !t.is_remote()) else {
            return;
        };
        let projects: Vec<String> = thread
            .projects
            .iter()
            .flatten()
            .map(|p| p.id.clone())
            .collect();
        let projects = suggested_projects(&projects, None, |id| self.live_project(id), 12);
        self.show_task_capture(text, projects, None, window, cx);
    }

    /// The task a done card's "Track: " row offers, if the user has added it.
    pub(crate) fn saved_task_offer(&self, thread_id: &str, row: &str) -> Option<&ProjectTask> {
        self.tasks.by_project.values().flatten().find(|t| {
            t.offer
                .as_ref()
                .is_some_and(|o| o.thread_id == thread_id && o.text == row)
        })
    }

    /// The open tasks waiting to close with this thread, lowest number
    /// first: the done card's Close rows.
    pub(crate) fn tasks_closing_with(&self, thread_id: &str) -> Vec<&ProjectTask> {
        let mut tasks: Vec<_> = self
            .tasks
            .by_project
            .values()
            .flatten()
            .filter(|t| {
                !t.state.closed() && t.closing.as_ref().is_some_and(|c| c.thread_id == thread_id)
            })
            .collect();
        tasks.sort_by_key(|t| t.number);
        tasks
    }

    /// The tick on a done card's Close row: whether the task closes when
    /// this thread is archived. Shown at once, and put back if the runner
    /// refuses.
    pub(crate) fn set_task_closing(&mut self, task_id: &str, on: bool, cx: &mut Context<Self>) {
        let was = self
            .tasks
            .by_project
            .values_mut()
            .flatten()
            .find(|t| t.id == task_id)
            .and_then(|t| t.closing.as_mut())
            .map(|c| std::mem::replace(&mut c.on, on));
        if was != Some(!on) {
            return;
        }
        let going = crate::call_action(
            self.client.clone(),
            "tasks.update",
            json!({"taskId": task_id, "closing": on}),
        );
        let id = task_id.to_owned();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = going.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(value) => {
                        if let Ok(task) =
                            serde_json::from_value::<ProjectTask>(value["task"].clone())
                        {
                            this.replace_task_if_newer(task);
                        }
                    }
                    Err(error) => {
                        if let Some(c) = this
                            .tasks
                            .by_project
                            .values_mut()
                            .flatten()
                            .find(|t| t.id == id)
                            .and_then(|t| t.closing.as_mut())
                        {
                            c.on = !on;
                        }
                        this.show_error(error.message, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Ticking a done card's "Track: " row: the task goes to Backlog at
    /// once, in the thread's projects, with no form and no message sent.
    /// The source thread stays unlinked, as with Save as task. The tick
    /// shows straight away and comes off again if the runner refuses.
    pub(crate) fn save_task_offer(&mut self, thread_id: &str, row: &str, cx: &mut Context<Self>) {
        let key = (thread_id.to_owned(), row.to_owned());
        let Some(text) = threadbear_core::project_tasks::track_offer(row) else {
            return;
        };
        if !self.task_workspace_on()
            || self.tasks.offers_saving.contains(&key)
            || self.saved_task_offer(thread_id, row).is_some()
        {
            return;
        }
        let Some(thread) = self.threads.get(thread_id).filter(|t| !t.is_remote()) else {
            return;
        };
        let projects: Vec<String> = thread
            .projects
            .iter()
            .flatten()
            .map(|p| p.id.clone())
            .collect();
        let projects = suggested_projects(&projects, None, |id| self.live_project(id), 12);
        let title = suggestion_title(text);
        let mut params = json!({
            "title": title,
            "list": "Backlog",
            "projectIds": projects,
            "offer": {"threadId": thread_id, "text": row},
        });
        if title != text {
            params["details"] = json!(text);
        }
        let going = crate::call_action(self.client.clone(), "tasks.create", params);
        self.tasks.offers_saving.insert(key.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = going.await;
            this.update(cx, |this, cx| {
                this.tasks.offers_saving.remove(&key);
                match result {
                    Ok(value) => {
                        if let Ok(task) =
                            serde_json::from_value::<ProjectTask>(value["task"].clone())
                        {
                            this.replace_task_if_newer(task);
                        }
                        this.flash_done("Added to Backlog", cx);
                    }
                    Err(error) => this.show_error(error.message, cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// ⌘N's task: the open thread's projects, else the Tasks filter's.
    pub(crate) fn open_task_capture(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let thread_projects: Vec<String> = self
            .command_thread(window, cx)
            .and_then(|id| self.threads.get(&id))
            .map(|t| t.projects.iter().flatten().map(|p| p.id.clone()).collect())
            .unwrap_or_default();
        let filtered = match &self.tasks.page.filter {
            Filter::Project(id) => Some(id.clone()),
            _ => None,
        };
        let projects = suggested_projects(
            &thread_projects,
            filtered.as_deref(),
            |id| self.live_project(id),
            12,
        );
        let why = (thread_projects.is_empty() && !projects.is_empty()).then_some("filter");
        self.show_task_capture("", projects, why, window, cx);
    }

    fn live_project(&self, id: &str) -> bool {
        self.project(id).is_some_and(|p| !p.archived)
    }

    fn show_task_capture(
        &mut self,
        text: &str,
        projects: Vec<String>,
        why: Option<&'static str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.task_workspace_on() || window.has_active_dialog(cx) {
            return;
        }
        let app = cx.weak_entity();
        let view = cx.new(|cx| {
            let mut form = TaskCapture::new(app, true, window, cx);
            form.prefill(text, projects, why, window, cx);
            form
        });
        let input = view.read(cx).input.clone();
        let opened = view.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            let submit = view.clone();
            dialog
                .w(px(600.))
                .child(view.clone())
                .footer(div())
                // Inputs submit through PressEnter. Auto-closing on Confirm would
                // drop the form before it receives that event with Reduce Motion.
                .on_ok(move |_, window, cx| {
                    let form = submit.read(cx);
                    let title = form.input.read(cx).focus_handle(cx);
                    let description = form.description.read(cx).focus_handle(cx);
                    let search = form.search.read(cx).focus_handle(cx);
                    // Return over the title, its padding or the dialog itself
                    // saves once (save guards against a second PressEnter).
                    // In the description it's a new line; in a menu it picks
                    // (the box's key handler takes it first). The separate
                    // Close button keeps its default action.
                    if title.within_focused(window, cx) {
                        submit.update(cx, |form, cx| form.save(window, cx));
                        return false;
                    }
                    !description.within_focused(window, cx) && !search.within_focused(window, cx)
                })
        });
        // open_dialog focuses the host synchronously, before we focus the input.
        opened.update(cx, |form, cx| form.dialog_focus = window.focused(cx));
        window.defer(cx, move |window, cx| {
            input.update(cx, |s, cx| s.focus(window, cx));
            crate::web_panels::keyboard_to_app(window);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::suggestion_title;

    #[test]
    fn a_long_follow_up_respects_the_runner_title_limit() {
        let prefix = "a".repeat(79);
        assert_eq!(suggestion_title(&format!("{prefix}🌱 next")), prefix);
        assert_eq!(suggestion_title("Research 🌱"), "Research 🌱");
    }
}
