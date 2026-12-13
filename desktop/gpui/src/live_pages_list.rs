// The Live pages list's views (the rules: core's live_pages.rs; the runner's
// side: docs/protocol/connection.md, `artifacts.list`). Three places show it,
// all from the one list the runner sends whole each time it changes:
//
// - the Live pages page, one of the activity bar's views: the pages under
//   their projects where the threads' list is, and the page picked in the
//   main panel, in the side pane's own HTML viewer (files.rs, `HOSTED_PAGE`),
//   bar and all;
// - a project's panel beside its threads (`shell::LIVE_PAGES`), whose rows
//   open as ordinary file tabs;
// - Open Anything's group (open_anything.rs).
//
// All of it is there only while the runner keeps the list (`on`, experiment
// livePagesList): with it off there's no button, no panel and no group.
//
// Browsing the list never counts as opening a page: only an open from a
// thread or from Open Anything is told to the runner (`record_page_open`), so
// a page opened once stays a one-off however often it's looked at here.
use crate::app::Threadbear;
use crate::files::{FilePanelView, HOSTED_PAGE};
use crate::home_page::mode_header;
use crate::icons;
use crate::push_button::PushButton;
use crate::shell::SidebarMode;
use crate::sidebar::{icon, palette, tipped, MenuAction, MenuRow, Palette};
use crate::sidebar::{LEADING, OUTER_INSET, TRAILING};
use crate::style::{self, px};
use crate::tips::Tip as _;
use crate::{call, call_action};
use gpui_kit::base::TestSupportExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex, ActiveTheme as _, Sizable as _, StyledExt as _};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::{json, Value};
use std::collections::HashSet;
use threadbear_core::highlights as core;
use threadbear_core::live_pages::{self as rules, LivePage, View};

/// The panel's rail button, and what a script clicks it by: not the page's
/// own name, which is the activity bar's button.
pub(crate) const PANEL_TIP: &str = "This project's live pages";
const SEARCH_TIP: &str = "Search pages by title";
const OPEN_WEB_TIP: &str = "Open this page's web copy in your browser";
const REMOVE_WEB_TIP: &str = "Take this page's web copy down, so its link stops working";
const FORGET_TIP: &str = "Take this page off the list";

/// What a row's menu does, by the page's id.
#[derive(Clone, Debug)]
pub(crate) enum PageAction {
    OpenBeside(String),
    CopyLink(String),
    Reveal(String),
    Forget(String),
}

/// Where a row is drawn: it says what a click does.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    /// The Live pages page's list: a click shows it in the main panel.
    List,
    /// A project's panel: a click opens it as a tab beside the thread.
    Panel,
}

/// What the views hold (`Threadbear::live_pages`).
pub(crate) struct LivePagesState {
    /// The runner keeps the list (`artifacts.list`'s `on`). Off until it
    /// says so, and none of this is drawn.
    pub(crate) on: bool,
    /// Once `artifacts.list` has answered.
    loaded: bool,
    /// Newest first, as the runner sends them.
    pub(crate) pages: Vec<LivePage>,
    /// The page in the main panel; None is the first row.
    pub(crate) picked: Option<String>,
    /// The filter: pages opened only once are left out of the list.
    pub(crate) hide_one_offs: bool,
    search: Option<(Entity<InputState>, Subscription)>,
    /// "forget:<id>" and "unpublish:<id>" while on their way.
    busy: HashSet<String>,
    list_scroll: ScrollHandle,
    panel_scroll: ScrollHandle,
    /// The main panel's viewer, drawing `HOSTED_PAGE` from the side pane's
    /// file state.
    host: Option<Entity<FilePanelView>>,
    /// Counts `artifacts.list` asks, so an older answer never replaces a
    /// newer one.
    asked: u64,
}

impl LivePagesState {
    pub(crate) fn new(hide_one_offs: bool) -> Self {
        LivePagesState {
            on: false,
            loaded: false,
            pages: Vec::new(),
            picked: None,
            hide_one_offs,
            search: None,
            busy: HashSet::new(),
            list_scroll: ScrollHandle::new(),
            panel_scroll: ScrollHandle::new(),
            host: None,
            asked: 0,
        }
    }

    fn page(&self, id: &str) -> Option<&LivePage> {
        self.pages.iter().find(|p| p.id == id)
    }
}

impl Threadbear {
    // ------------------------------------------------------------ the list

    /// After hello, on opening the page and when the experiments change: the
    /// list, and whether the runner keeps one. `refresh` has it read the web
    /// copies again.
    pub(crate) fn load_live_pages(&mut self, refresh: bool, cx: &mut Context<Self>) {
        let client = self.client.clone();
        self.live_pages.asked += 1;
        let asked = self.live_pages.asked;
        cx.spawn(async move |this, cx| {
            let answer = call(client, "artifacts.list", json!({ "refresh": refresh })).await;
            this.update(cx, |this, cx| {
                if this.live_pages.asked != asked {
                    return;
                }
                match answer {
                    Ok(v) => this.set_live_pages(v["on"] == true, &v["pages"], cx),
                    // A runner from before the list: there's none.
                    Err(e) if e.code == -32601 => this.set_live_pages(false, &Value::Null, cx),
                    // Not connected, say: what's shown stays until it is.
                    Err(_) => {}
                }
            })
            .ok();
        })
        .detach();
    }

    /// `artifacts.updated`: the whole list again.
    pub(crate) fn live_pages_updated(&mut self, pages: &Value, cx: &mut Context<Self>) {
        if self.live_pages.on {
            // An answer still on its way was read before this.
            self.live_pages.asked += 1;
            self.set_live_pages(true, pages, cx);
        } else {
            // Sent only while the list is kept: learn that from the runner.
            self.load_live_pages(false, cx);
        }
    }

    fn set_live_pages(&mut self, on: bool, pages: &Value, cx: &mut Context<Self>) {
        self.live_pages.on = on;
        self.live_pages.loaded = true;
        self.live_pages.pages = if on {
            LivePage::decode_list(pages)
        } else {
            Vec::new()
        };
        // The list switched off with its page up: back to the Inbox.
        if !on && self.mode == SidebarMode::LivePages {
            self.set_mode(SidebarMode::Inbox, cx);
        }
        cx.notify();
    }

    /// The page, with `pick` in the main panel if one's named. Nothing while
    /// the runner keeps no list.
    pub(crate) fn show_live_pages(&mut self, pick: Option<String>, cx: &mut Context<Self>) {
        if !self.live_pages.on {
            return;
        }
        if pick.is_some() {
            self.live_pages.picked = pick;
        }
        self.set_mode(SidebarMode::LivePages, cx);
        // set_mode leaves things be when the view's already up with its page.
        self.shows_home = true;
        self.load_live_pages(true, cx);
        cx.notify();
    }

    /// Whether the Live pages page is what the main panel shows.
    pub(crate) fn live_pages_page_showing(&self) -> bool {
        self.home_page() == Some(SidebarMode::LivePages) && self.projects.open.is_none()
    }

    /// The projects whose pages the panel beside the open thread lists: the
    /// thread's own. None on a project's page, with no thread, or for
    /// another Mac's thread, whose files aren't this Mac's.
    fn live_pages_panel_projects(&self) -> Vec<&str> {
        if !self.live_pages.on || self.projects.open.is_some() {
            return Vec::new();
        }
        self.open_thread()
            .filter(|t| !t.is_remote())
            .and_then(|t| t.projects.as_ref())
            .map(|projects| projects.iter().map(|p| p.id.as_str()).collect())
            .unwrap_or_default()
    }

    /// How many pages the panel has: its rail button is there, and the panel
    /// can be shown, only with at least one.
    pub(crate) fn live_pages_panel_count(&self) -> usize {
        let projects = self.live_pages_panel_projects();
        if projects.is_empty() {
            return 0;
        }
        rules::count_for_projects(&self.live_pages.pages, &projects)
    }

    fn live_pages_panel_pages(&self) -> Vec<LivePage> {
        rules::for_projects(&self.live_pages.pages, &self.live_pages_panel_projects())
    }

    /// Tells the runner the user opened an HTML page (`artifacts.recordOpen`),
    /// from `thread_id` if from a thread. Not for a look at one on the Live
    /// pages page or in a project's panel.
    pub(crate) fn record_page_open(&self, path: &str, thread_id: Option<&str>) {
        if !self.live_pages.on || !rules::counts_as_page(path) {
            return;
        }
        let client = self.client.clone();
        let params = json!({ "path": path, "threadId": thread_id });
        // Nothing waits on it: the list comes back as `artifacts.updated`.
        crate::RT.spawn(async move { client.call("artifacts.recordOpen", params).await });
    }

    // ------------------------------------------------------- search, filter

    /// The list's search box, made the first time it's drawn.
    fn live_pages_search(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some((search, _)) = &self.live_pages.search {
            return search.clone();
        }
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search live pages"));
        let events = cx.subscribe(&search, |_, _, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                cx.notify();
            }
        });
        self.live_pages.search = Some((search.clone(), events));
        search
    }

    /// What's typed in the search.
    fn live_pages_query(&self, cx: &App) -> String {
        self.live_pages
            .search
            .as_ref()
            .map(|(search, _)| search.read(cx).value().trim().to_owned())
            .unwrap_or_default()
    }

    /// The filter's toggle: kept between launches with the other views' ways.
    fn set_live_pages_hide_one_offs(&mut self, hide: bool, cx: &mut Context<Self>) {
        if self.live_pages.hide_one_offs == hide {
            return;
        }
        self.live_pages.hide_one_offs = hide;
        self.settings.saved.live_pages_hide_one_offs = hide.then_some(true);
        self.save_settings_soon(cx);
        cx.notify();
    }

    // ------------------------------------------------------------- actions

    /// A row of the page's list, clicked: it's the page in the main panel. One
    /// with only a web copy to show opens that in the browser too.
    fn pick_live_page(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(page) = self.live_pages.page(id) else {
            return;
        };
        let web = match page.view() {
            View::Web { url, .. } => Some(url),
            View::Page { .. } | View::Gone => None,
        };
        self.live_pages.picked = Some(id.to_owned());
        if let Some(url) = web {
            crate::open_gate::open_web(&url, cx);
        }
        cx.notify();
    }

    /// The page as a file tab beside the open thread, back on its thread if
    /// a page had the main panel. `counted` for one opened from Open
    /// Anything, not for one picked off the list. False with no file to show
    /// or no thread of this Mac's to show it beside.
    pub(crate) fn open_live_page_beside(
        &mut self,
        id: &str,
        counted: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(page) = self.live_pages.page(id).cloned() else {
            return false;
        };
        let Some(path) = page.file().map(str::to_owned) else {
            return false;
        };
        let Some(thread) = self.open_thread().filter(|t| !t.is_remote()).cloned() else {
            return false;
        };
        if self.home_page().is_some() || self.projects.open.is_some() {
            self.open(thread.id.clone(), window, cx);
            // Now, not when the app's next looked at: the thread's own tabs
            // come back first, and the page's viewer here lets go of the
            // file, so the new tab is neither closed with the page's nor
            // drawing the same file twice.
            self.main_context_maybe_changed(cx);
        }
        let (title, live) = (Some(page.title.clone()), page.shown_by_agent);
        if counted {
            self.open_preview_panel(&path, title, None, live, None, &thread, cx);
        } else {
            self.show_preview_panel(&path, title, None, live, None, &thread, cx);
        }
        window.refresh();
        true
    }

    /// A row of a project's Live pages panel, clicked: opens its file as a
    /// tab beside the thread, or its web copy in the browser when there is no
    /// file, or the Live pages page when the file has gone and there's no web
    /// copy so the user can remove it.
    fn open_live_page_from_panel(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.open_live_page_beside(id, false, window, cx) {
            return;
        }
        let Some(page) = self.live_pages.page(id) else {
            return;
        };
        match page.view() {
            View::Web { url, .. } => {
                crate::open_gate::open_web(&url, cx);
            }
            View::Gone => {
                self.unfold_threads(cx);
                self.show_live_pages(Some(id.to_owned()), cx);
            }
            View::Page { .. } => {}
        }
    }

    /// Open Anything's pick: Return shows it on the Live pages page, ⌘Return
    /// beside the thread. Either is the user opening it, so it's counted.
    pub(crate) fn open_anything_live_page(
        &mut self,
        id: &str,
        beside: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if beside && self.open_live_page_beside(id, true, window, cx) {
            return;
        }
        if let Some(path) = self.live_pages.page(id).and_then(|p| p.file()) {
            self.record_page_open(path, None);
        }
        self.unfold_threads(cx);
        self.show_live_pages(Some(id.to_owned()), cx);
    }

    /// Remove from list: gone at once, and back with the runner's reason if
    /// it says no.
    fn forget_live_page(&mut self, id: String, cx: &mut Context<Self>) {
        let key = format!("forget:{id}");
        if !self.live_pages.busy.insert(key.clone()) {
            return;
        }
        let Some(at) = self.live_pages.pages.iter().position(|p| p.id == id) else {
            self.live_pages.busy.remove(&key);
            return;
        };
        let was = self.live_pages.pages.remove(at);
        if self.live_pages.picked.as_deref() == Some(id.as_str()) {
            self.live_pages.picked = None;
        }
        let request = call_action(self.client.clone(), "artifacts.forget", json!({ "id": id }));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.live_pages.busy.remove(&key);
                match result {
                    Ok(v) if v["forgotten"] == true => {}
                    // Still listed there (a web copy came up meanwhile): as
                    // the runner has it.
                    Ok(_) => this.load_live_pages(false, cx),
                    Err(e) => {
                        if this.live_pages.page(&was.id).is_none() {
                            this.live_pages.pages.push(was);
                            this.live_pages
                                .pages
                                .sort_by_key(|page| std::cmp::Reverse(page.at));
                        }
                        this.show_error(e.message, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Remove web copy, for a page with no file to open: by its id
    /// (`artifacts.manage`'s `source`). Its button spins until the runner
    /// answers; the row follows from the list it then sends.
    fn remove_live_page_web_copy(&mut self, id: String, cx: &mut Context<Self>) {
        let Some(url) = self
            .live_pages
            .page(&id)
            .filter(|p| p.can_manage_by_id())
            .and_then(|p| p.url.clone())
        else {
            return;
        };
        let key = format!("unpublish:{id}");
        if !self.live_pages.busy.insert(key.clone()) {
            return;
        }
        let request = call_action(
            self.client.clone(),
            "artifacts.manage",
            json!({ "source": id, "action": "unpublish", "expected": url }),
        );
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.live_pages.busy.remove(&key);
                match result {
                    Ok(v) if v["changed"] == true => {}
                    Ok(_) => this.show_error(
                        "The web copy changed elsewhere. Check it and try again.".to_owned(),
                        cx,
                    ),
                    Err(e) => this.show_error(e.message, cx),
                }
                this.load_live_pages(false, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// A row's right-click menu: only what this page can do.
    fn live_page_menu_rows(&self, page: &LivePage) -> Vec<MenuRow> {
        let id = &page.id;
        let item = |title: &str, symbol: &'static str, action: PageAction| {
            MenuRow::item(title, symbol, MenuAction::LivePage(action))
        };
        let mut rows = Vec::new();
        let beside = self.open_thread().is_some_and(|t| !t.is_remote());
        if page.file().is_some() && beside {
            rows.push(item(
                "Open in Side Pane",
                "sidebar.right",
                PageAction::OpenBeside(id.clone()),
            ));
        }
        if page.url.is_some() {
            rows.push(item("Copy Link", "link", PageAction::CopyLink(id.clone())));
        }
        if page.file().is_some() {
            rows.push(item(
                crate::files::REVEAL_TITLE,
                "folder",
                PageAction::Reveal(id.clone()),
            ));
        }
        if page.can_forget() {
            rows.push(item(
                "Remove from List",
                "trash",
                PageAction::Forget(id.clone()),
            ));
        }
        rows
    }

    fn open_live_page_menu(
        &mut self,
        id: &str,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The row's own press either way: never the dock panel's menu under it.
        cx.stop_propagation();
        let Some(page) = self.live_pages.page(id) else {
            return;
        };
        let rows = self.live_page_menu_rows(page);
        if rows.is_empty() {
            return;
        }
        self.open_menu(None, rows, position, false, window, cx);
    }

    /// A line of a row's menu, chosen (sidebar.rs, `run_menu_action`).
    pub(crate) fn run_live_page_action(
        &mut self,
        action: PageAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match action {
            PageAction::OpenBeside(id) => {
                self.open_live_page_beside(&id, false, window, cx);
            }
            PageAction::CopyLink(id) => {
                if let Some(url) = self.live_pages.page(&id).and_then(|p| p.url.clone()) {
                    cx.write_to_clipboard(ClipboardItem::new_string(url));
                    self.flash_done("Link copied", cx);
                }
            }
            PageAction::Reveal(id) => {
                if let Some(path) = self.live_pages.page(&id).and_then(|p| p.file()) {
                    let path = path.to_owned();
                    crate::files::reveal(&path, crate::open_gate::Origin::ThisMac, cx);
                }
            }
            PageAction::Forget(id) => self.forget_live_page(id, cx),
        }
        cx.notify();
    }

    // ----------------------------------------------------- the page's list

    /// The list where the threads' is: its name and count, the search with
    /// the filter beside it, then the pages under their projects.
    pub(crate) fn render_live_pages_list(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = palette(cx);
        let search = self.live_pages_search(window, cx);
        let query = self.live_pages_query(cx);
        let hide = self.live_pages.hide_one_offs;
        let groups = rules::groups(&self.live_pages.pages, &query, hide);
        let picked = self
            .live_pages_page_showing()
            .then(|| {
                rules::picked(
                    &self.live_pages.pages,
                    &groups,
                    self.live_pages.picked.as_deref(),
                )
            })
            .flatten()
            .map(|page| page.id.clone());
        let note = |text: &'static str| {
            div()
                .pl(px(LEADING))
                .pr(px(TRAILING))
                .pt(px(10.))
                .text_size(px(style::size::SIDEBAR_PREVIEW))
                .line_height(px(17.))
                .text_color(p.secondary)
                .child(text)
        };
        let mut rows = v_flex().px(px(OUTER_INSET)).pt(px(2.)).pb(px(32.));
        if !self.live_pages.loaded {
            rows = rows.child(note("Loading…"));
        } else if groups.is_empty() && !self.live_pages.pages.is_empty() {
            rows = rows.child(note(rules::NO_MATCH));
        }
        for group in &groups {
            rows = rows.child(group_heading(&group.title, group.pages.len(), &p));
            for page in &group.pages {
                let lit = picked.as_deref() == Some(page.id.as_str());
                rows = rows.child(self.render_live_page_row(page, Place::List, lit, &p, cx));
            }
        }
        let side = p.side;
        v_flex()
            .relative()
            .size_full()
            .bg(p.side)
            .child(mode_header(
                rules::TITLE,
                Some(self.live_pages.pages.len()),
                &p,
            ))
            .child(
                h_flex()
                    .flex_none()
                    .items_center()
                    .gap(px(6.))
                    .pl(px(OUTER_INSET + 6.))
                    .pr(px(OUTER_INSET + 4.))
                    .pb(px(6.))
                    .child(self.render_live_pages_search(&search, &p, cx))
                    .child(self.render_live_pages_filter(&p, cx)),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("live-pages-list")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.live_pages.list_scroll)
                            .child(rows),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(px(34.))
                            .bg(linear_gradient(
                                180.,
                                linear_color_stop(side.opacity(0.), 0.),
                                linear_color_stop(side, 0.88),
                            )),
                    ),
            )
            .into_any_element()
    }

    /// The search box: the glass, then the field, on a faint fill.
    fn render_live_pages_search(
        &mut self,
        search: &Entity<InputState>,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let clear = search.clone();
        div()
            .id("live-pages-search")
            .tip(SEARCH_TIP)
            .flex_1()
            .min_w_0()
            .h(px(28.))
            .pl(px(9.))
            .pr(px(6.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(7.))
            .bg(p.field_fill)
            .border(gpui_kit::px(0.5))
            .border_color(p.hairline)
            // Escape clears it, as the Projects page's.
            .capture_key_down(cx.listener(move |_, ev: &KeyDownEvent, window, cx| {
                if ev.keystroke.key == "escape" && !clear.read(cx).value().is_empty() {
                    clear.update(cx, |s, cx| s.set_value("", window, cx));
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(
                icons::symbol("magnifyingglass")
                    .with_size(px(12.))
                    .text_color(p.faint),
            )
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(search)
                        .appearance(false)
                        .small()
                        .cleanable(true)
                        .pl(px(0.)),
                ),
            )
            .into_any_element()
    }

    /// The filter beside the search: an icon, lit while pages opened only
    /// once are hidden.
    fn render_live_pages_filter(&mut self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let on = self.live_pages.hide_one_offs;
        let (hover, pressed, selected) = (p.icon_hover, p.icon_pressed, p.selected);
        let color = if on { p.accent } else { p.secondary };
        tipped!(
            div()
                .flex_none()
                .size(px(26.))
                .rounded(px(6.))
                .flex()
                .items_center()
                .justify_center()
                .when(on, move |s| s.bg(selected))
                .hover(move |s| s.bg(hover)),
            "live-pages-filter",
            if on {
                rules::FILTER_ON_TIP
            } else {
                rules::FILTER_OFF_TIP
            }
        )
        .active(move |s| s.bg(pressed))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.set_live_pages_hide_one_offs(!on, cx)
        }))
        .child(icon("line.3.horizontal.decrease", 14., color))
        .into_any_element()
    }

    /// One page: who can open it, its title on one line, the quiet line
    /// under it and when it was last opened. What doesn't fit is its tooltip.
    fn render_live_page_row(
        &mut self,
        page: &LivePage,
        place: Place,
        lit: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let id = page.id.clone();
        let (name, label) = match place {
            Place::List => (
                format!("live-page-row-{id}"),
                format!("Show {}", page.title),
            ),
            Place::Panel => (
                format!("live-page-panel-row-{id}"),
                format!("Open {} beside the thread", page.title),
            ),
        };
        let tip = format!("{}\n{}", page.title, page.tip(&crate::files::home_dir()));
        let (hover, selected) = (p.hover, p.selected);
        let mark = if page.missing {
            p.faint
        } else if page.public {
            style::tick_green(cx)
        } else {
            p.secondary
        };
        let time = threadbear_core::sidebar::relative_short(
            page.at,
            &threadbear_core::sidebar::local_now(),
        );
        let (click_id, menu_id) = (id.clone(), id);
        h_flex()
            .id(ElementId::Name(name.into()))
            .test_support()
            .role(Role::ListItem)
            .aria_label(label)
            .tip(tip)
            .items_start()
            .gap(px(8.))
            .mt(px(1.))
            .pl(px(LEADING))
            .pr(px(TRAILING))
            .py(px(6.))
            .rounded(px(6.))
            .when(lit, move |s| s.bg(selected))
            .when(!lit, move |s| s.hover(move |s| s.bg(hover)))
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| match place {
                    Place::List => this.pick_live_page(&click_id, cx),
                    Place::Panel => {
                        this.open_live_page_from_panel(&click_id, window, cx);
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    this.open_live_page_menu(&menu_id, ev.position, window, cx)
                }),
            )
            .child(
                div()
                    .flex_none()
                    .pt(px(2.))
                    .child(icon(page.symbol(), 14., mark)),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap(px(1.))
                    .child(
                        div()
                            .truncate()
                            .text_size(px(style::size::SIDEBAR_TITLE))
                            .line_height(px(18.))
                            .font_medium()
                            .text_color(p.fg)
                            .child(page.title.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(style::size::DETAIL))
                            .line_height(px(15.))
                            .text_color(p.secondary)
                            .child(page.status_line()),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .pt(px(2.))
                    .text_size(px(style::size::SIDEBAR_META))
                    .line_height(px(15.))
                    .text_color(p.faint)
                    .child(time),
            )
            .into_any_element()
    }

    // ------------------------------------------------------ the main panel

    /// The page picked, and what the main panel does with it.
    fn live_page_shown(&self, cx: &App) -> Option<LivePage> {
        let query = self.live_pages_query(cx);
        let groups = rules::groups(
            &self.live_pages.pages,
            &query,
            self.live_pages.hide_one_offs,
        );
        rules::picked(
            &self.live_pages.pages,
            &groups,
            self.live_pages.picked.as_deref(),
        )
        .cloned()
    }

    /// Whether the picked page's file is in a panel of its own that's in
    /// front: one file is drawn in one place at a time (web_panels.rs,
    /// `earlier_preview`), so the main panel says where it is instead.
    fn live_page_open_elsewhere(&self, path: &str, cx: &App) -> bool {
        self.dock.read(cx).is_showing(&core::file_panel(path))
    }

    /// The viewer's file, kept in step with the page picked: set once this
    /// frame is drawn, as it's the side pane's to change.
    fn host_live_page(&mut self, want: Option<(String, String, bool)>, cx: &mut Context<Self>) {
        let have = self
            .side
            .read(cx)
            .hosted_page()
            .map(|(path, live)| (path.to_owned(), live));
        if have == want.as_ref().map(|(path, _, live)| (path.clone(), *live)) {
            return;
        }
        let side = self.side.clone();
        cx.defer(move |cx| {
            side.update(cx, |side, cx| {
                side.show_hosted_page(
                    want.as_ref()
                        .map(|(path, title, live)| (path.as_str(), title.clone(), *live)),
                    cx,
                );
            });
        });
    }

    /// The main panel moved off the Live pages page: its viewer lets go of
    /// the file (thread_panels.rs, `main_context_maybe_changed`).
    pub(crate) fn live_pages_page_left(&mut self, cx: &mut Context<Self>) {
        if self.live_pages_page_showing() || self.side.read(cx).hosted_page().is_none() {
            return;
        }
        self.side
            .update(cx, |side, cx| side.show_hosted_page(None, cx));
    }

    /// The main panel: the page picked, in the side pane's own viewer with
    /// its bar; or a line and its buttons for one with no file to show.
    pub(crate) fn render_live_pages_home(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let background = cx.theme().background;
        let shown = self.live_page_shown(cx);
        let view = shown.as_ref().map(|page| page.view());
        let file = match (&shown, &view) {
            (Some(page), Some(View::Page { path })) if !self.live_page_open_elsewhere(path, cx) => {
                Some((path.clone(), page.title.clone(), page.shown_by_agent))
            }
            _ => None,
        };
        let hosted = file.is_some()
            && self
                .side
                .read(cx)
                .hosted_page()
                .map(|(path, live)| (path.to_owned(), live))
                == file.as_ref().map(|(path, _, live)| (path.clone(), *live));
        self.host_live_page(file, cx);
        let body: AnyElement = match (shown, view) {
            (None, _) | (_, None) => {
                let text = if !self.live_pages.loaded {
                    "Loading…"
                } else if self.live_pages.pages.is_empty() {
                    rules::EMPTY
                } else {
                    rules::NO_MATCH
                };
                home_note(text, cx)
            }
            (Some(_), Some(View::Page { .. })) if hosted => {
                let side = self.side.clone();
                let view = self
                    .live_pages
                    .host
                    .get_or_insert_with(|| {
                        cx.new(|cx| FilePanelView::new(side, HOSTED_PAGE.to_owned(), cx))
                    })
                    .clone();
                AnyView::from(view).into_any_element()
            }
            (Some(page), Some(View::Page { path })) => {
                if self.live_page_open_elsewhere(&path, cx) {
                    home_note_owned(format!("{} is open in a panel of its own.", page.title), cx)
                } else {
                    // The frame before its viewer has it.
                    div().size_full().into_any_element()
                }
            }
            (Some(page), Some(View::Web { url, missing })) => {
                self.render_live_page_web_only(&page, url, missing, cx)
            }
            (Some(page), Some(View::Gone)) => self.render_live_page_gone(&page, cx),
        };
        div()
            .id("live-pages-home")
            .size_full()
            .bg(background)
            .child(body)
            .into_any_element()
    }

    /// A page with only its web copy to show: what it is in one line, Open
    /// on web, and Remove web copy where the runner can do it by the id.
    fn render_live_page_web_only(
        &mut self,
        page: &LivePage,
        url: String,
        missing: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let line = if missing {
            "Its file has been moved or deleted, so it opens in your browser from its web copy."
        } else {
            "Its file isn't on this Mac, so it opens in your browser from its web copy."
        };
        let open = PushButton::new("live-page-open-web", "Open on web", OPEN_WEB_TIP).render(
            cx,
            move |_, _, cx| {
                crate::open_gate::open_web(&url, cx);
            },
        );
        let mut buttons = h_flex().gap(px(8.)).child(open);
        if page.can_manage_by_id() {
            let id = page.id.clone();
            let busy = self.live_pages.busy.contains(&format!("unpublish:{id}"));
            buttons = buttons.child(
                PushButton::new("live-page-remove-web", "Remove web copy", REMOVE_WEB_TIP)
                    .busy(busy)
                    .render(
                        cx,
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.remove_live_page_web_copy(id.clone(), cx)
                        }),
                    ),
            );
        }
        home_card(page, line, buttons.into_any_element(), cx)
    }

    /// A page whose file has gone, with no web copy: all there is to do is
    /// take it off the list.
    fn render_live_page_gone(&mut self, page: &LivePage, cx: &mut Context<Self>) -> AnyElement {
        let id = page.id.clone();
        let busy = self.live_pages.busy.contains(&format!("forget:{id}"));
        let forget = PushButton::new("live-page-forget", "Remove from list", FORGET_TIP)
            .busy(busy)
            .render(
                cx,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.forget_live_page(id.clone(), cx)
                }),
            );
        home_card(
            page,
            "Its file has been moved or deleted, and it has no web copy.",
            h_flex().child(forget).into_any_element(),
            cx,
        )
    }

    // -------------------------------------------------- a project's panel

    /// The panel beside a project's thread: that project's pages, newest
    /// first, each opening as a file tab.
    pub(crate) fn render_live_pages_panel(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = palette(cx);
        let background = cx.theme().background;
        let pages = self.live_pages_panel_pages();
        let mut rows = v_flex().px(px(OUTER_INSET)).pt(px(8.)).pb(px(24.));
        if pages.is_empty() {
            rows = rows.child(
                div()
                    .pl(px(LEADING))
                    .pr(px(TRAILING))
                    .pt(px(6.))
                    .text_size(px(style::size::LABEL))
                    .line_height(px(17.))
                    .text_color(p.secondary)
                    .child("No pages from this project yet."),
            );
        }
        for page in &pages {
            let lit = page
                .file()
                .is_some_and(|path| self.live_page_open_elsewhere(path, cx));
            rows = rows.child(self.render_live_page_row(page, Place::Panel, lit, &p, cx));
        }
        div()
            .size_full()
            .bg(background)
            .child(
                div()
                    .id("live-pages-panel")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.live_pages.panel_scroll)
                    .child(rows),
            )
            .into_any_element()
    }

    // ---------------------------------------------------------- the dump

    /// The views in the dump: the list as it's drawn, the page picked and
    /// what the main panel makes of it, and the project's panel.
    #[cfg(feature = "automation")]
    pub(crate) fn live_pages_dump(&self, cx: &App) -> Value {
        let now = threadbear_core::sidebar::local_now();
        let home = crate::files::home_dir();
        let row = |page: &LivePage| {
            json!({
                "id": page.id,
                "title": page.title,
                "status": page.status_line(),
                "symbol": page.symbol(),
                "time": threadbear_core::sidebar::relative_short(page.at, &now),
                "tip": page.tip(&home),
                "oneOff": page.one_off,
                "opens": page.opens,
            })
        };
        let query = self.live_pages_query(cx);
        let hide = self.live_pages.hide_one_offs;
        let groups = rules::groups(&self.live_pages.pages, &query, hide);
        let shown = self
            .live_pages_page_showing()
            .then(|| self.live_page_shown(cx))
            .flatten();
        let picked = shown.as_ref().map(|page| {
            let mut out = serde_json::Map::new();
            out.insert("id".into(), json!(page.id));
            out.insert("title".into(), json!(page.title));
            match page.view() {
                View::Page { path } => {
                    out.insert("kind".into(), json!("page"));
                    let elsewhere = self.live_page_open_elsewhere(&path, cx);
                    out.insert("openElsewhere".into(), json!(elsewhere));
                    let side = self.side.read(cx);
                    let hosted = side.hosted_page().is_some_and(|(p, _)| p == path);
                    out.insert("hosted".into(), json!(hosted));
                    if hosted {
                        side.fill_preview_panel_dump(&mut out, HOSTED_PAGE, cx);
                    }
                    out.insert("path".into(), json!(path));
                }
                View::Web { url, missing } => {
                    out.insert("kind".into(), json!("web"));
                    out.insert("url".into(), json!(url));
                    out.insert("missing".into(), json!(missing));
                    let mut buttons = vec!["Open on web"];
                    if page.can_manage_by_id() {
                        buttons.push("Remove web copy");
                    }
                    out.insert("buttons".into(), json!(buttons));
                }
                View::Gone => {
                    out.insert("kind".into(), json!("gone"));
                    out.insert("buttons".into(), json!(["Remove from list"]));
                }
            }
            Value::Object(out)
        });
        let panel_pages = self.live_pages_panel_pages();
        let note = if !self.live_pages.loaded {
            Some("Loading…")
        } else if self.live_pages.pages.is_empty() {
            Some(rules::EMPTY)
        } else if groups.is_empty() {
            Some(rules::NO_MATCH)
        } else {
            None
        };
        let filter_tip = if hide {
            rules::FILTER_ON_TIP
        } else {
            rules::FILTER_OFF_TIP
        };
        json!({
            "on": self.live_pages.on,
            "loaded": self.live_pages.loaded,
            "count": self.live_pages.pages.len(),
            "hideOneOffs": hide,
            "filterTip": filter_tip,
            "query": query,
            "groups": groups.iter().map(|g| json!({
                "title": g.title,
                "project": g.project,
                "count": g.pages.len(),
                "rows": g.pages.iter().map(row).collect::<Vec<_>>(),
            })).collect::<Vec<_>>(),
            "note": note,
            "picked": picked,
            "panel": {
                "available": !panel_pages.is_empty(),
                "showing": self.dock.read(cx).is_showing(crate::shell::LIVE_PAGES),
                "rows": panel_pages.iter().map(row).collect::<Vec<_>>(),
            },
            "busy": self.live_pages.busy.iter().collect::<Vec<_>>(),
        })
    }
}

/// A group's heading in the list: the project's name and how many pages.
fn group_heading(title: &str, count: usize, p: &Palette) -> impl IntoElement {
    h_flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .pl(px(LEADING))
        .pr(px(TRAILING))
        .pt(px(12.))
        .pb(px(4.))
        .text_size(px(style::size::DETAIL))
        .font_semibold()
        .text_color(p.secondary)
        .child(div().min_w_0().truncate().child(title.to_owned()))
        .child(div().flex_none().font_normal().child(count.to_string()))
}

/// A quiet line in the middle of the main panel.
fn home_note(text: &'static str, cx: &App) -> AnyElement {
    home_note_owned(text.to_owned(), cx)
}

fn home_note_owned(text: String, cx: &App) -> AnyElement {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p(px(32.))
        .text_size(px(style::size::LABEL))
        .line_height(px(18.))
        .text_color(style::secondary_text(cx))
        .child(div().max_w(px(420.)).text_center().child(text))
        .into_any_element()
}

/// The main panel for a page with no file to show: its name, one line on
/// why, and what can be done.
fn home_card(page: &LivePage, line: &'static str, buttons: AnyElement, cx: &App) -> AnyElement {
    let secondary = style::secondary_text(cx);
    v_flex()
        .size_full()
        .items_center()
        .justify_center()
        .gap(px(10.))
        .p(px(32.))
        .child(icon(page.symbol(), 26., style::faint_text(cx)))
        .child(
            div()
                .max_w(px(460.))
                .text_center()
                .text_size(px(17.))
                .line_height(px(22.))
                .font_semibold()
                .text_color(style::label_text(cx))
                .child(page.title.clone()),
        )
        .child(
            div()
                .max_w(px(460.))
                .text_center()
                .text_size(px(style::size::LABEL))
                .line_height(px(18.))
                .text_color(secondary)
                .child(line),
        )
        .child(div().pt(px(6.)).child(buttons))
        .into_any_element()
}

/// The script's `live-pages`: `"search"` types in the list's search box,
/// `"hideOneOffs"` sets the filter, and `"menu": "<title>"` says what that
/// row's right-click menu offers (`"click": "<item>"` chooses one). Rows
/// and buttons are clicked by their labels, as anything is (`click`).
#[cfg(feature = "automation")]
pub(crate) fn automation(
    app: &Entity<Threadbear>,
    cmd: &Value,
    window: &mut Window,
    cx: &mut App,
) -> Result<Value, String> {
    if !app.read(cx).live_pages.on {
        return Err("the runner keeps no Live pages list".into());
    }
    if let Some(text) = cmd["search"].as_str() {
        let search = app.update(cx, |t, cx| t.live_pages_search(window, cx));
        search.update(cx, |s, cx| s.set_value(text.to_owned(), window, cx));
        // set_value doesn't say Change, as a person's typing does.
        app.update(cx, |_, cx| cx.notify());
    }
    if let Some(hide) = cmd["hideOneOffs"].as_bool() {
        app.update(cx, |t, cx| t.set_live_pages_hide_one_offs(hide, cx));
    }
    if let Some(title) = cmd["menu"].as_str() {
        let page = app
            .read(cx)
            .live_pages
            .pages
            .iter()
            .find(|p| p.title == title)
            .cloned()
            .ok_or_else(|| format!("no page called {title:?}"))?;
        let rows = app.read(cx).live_page_menu_rows(&page);
        let Some(click) = cmd["click"].as_str() else {
            let titles: Vec<&str> = rows.iter().map(|r| r.title.as_str()).collect();
            return Ok(json!(format!("ok {}", titles.join(" | "))));
        };
        if !rows.iter().any(|r| r.title == click) {
            return Err(format!("its menu has no {click:?}"));
        }
        let id = page.id;
        let action = match click {
            "Open in Side Pane" => PageAction::OpenBeside(id),
            "Copy Link" => PageAction::CopyLink(id),
            "Remove from List" => PageAction::Forget(id),
            _ => PageAction::Reveal(id),
        };
        app.update(cx, |t, cx| t.run_live_page_action(action, window, cx));
    }
    Ok(json!("ok"))
}
