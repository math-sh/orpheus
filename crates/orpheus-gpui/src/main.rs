#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod assets;
mod daemon_client;
mod env;
mod rpc;
mod state;
mod terminal;
mod theme;
mod ui;
mod views;

use std::time::{Duration, Instant};

use gpui::{
    App, AsyncApp, Bounds, Context, Entity, KeyDownEvent, TitlebarOptions, Window, WindowBounds,
    WindowDecorations, WindowOptions, div, point, prelude::*, px, size,
};
use gpui_platform::application;
use orpheus_core::daemon;

use state::panel::PanelTab;
use state::shortcuts::{Action, action_for};
use state::{AppModel, Modal, View};
use ui::primitives::{BtnKind, btn};
use views::agent_view::AgentView;
use views::archive::ArchiveView;
use views::automations::AutomationsView;
use views::board::render_board;
use views::bots::BotsView;
use views::new_task::NewTaskModal;
use views::office::OfficeView;
use views::palette::PaletteModal;
use views::race::RaceView;
use views::settings::SettingsView;
use views::sidebar::render_sidebar;
use views::spend::SpendView;
use views::welcome::render_welcome;

struct RootWindow {
    model: Entity<AppModel>,
    bench: Option<BenchState>,
    last_title: String,
    agent_view: Option<(String, Entity<AgentView>)>,
    race_view: Option<(String, Entity<RaceView>)>,
    bots_view: Option<Entity<BotsView>>,
    office_view: Option<Entity<OfficeView>>,
    archive_view: Option<Entity<ArchiveView>>,
    spend_view: Option<Entity<SpendView>>,
    automations_view: Option<Entity<AutomationsView>>,
    settings_view: Option<Entity<SettingsView>>,
    modal_new: Option<Entity<NewTaskModal>>,
    modal_palette: Option<Entity<PaletteModal>>,
}

struct BenchState {
    t0: Instant,
    daemon_ms: f64,
    init_ms: f64,
    compositor: &'static str,
    reported: bool,
}

impl RootWindow {
    fn new(
        model: Entity<AppModel>,
        bench: Option<BenchState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        cx.observe_window_appearance(window, |_, window, cx| {
            window.refresh();
            cx.notify();
        })
        .detach();
        cx.observe_window_activation(window, |_, window, cx| {
            window.refresh();
            cx.notify();
        })
        .detach();
        cx.observe_window_bounds(window, |_, window, cx| {
            window.refresh();
            cx.notify();
        })
        .detach();
        cx.observe_button_layout_changed(window, |_, window, cx| {
            window.refresh();
            cx.notify();
        })
        .detach();
        window.set_window_title("Orpheus");
        Self {
            model,
            bench,
            last_title: "Orpheus".into(),
            agent_view: None,
            race_view: None,
            bots_view: None,
            office_view: None,
            archive_view: None,
            spend_view: None,
            automations_view: None,
            settings_view: None,
            modal_new: None,
            modal_palette: None,
        }
    }

    fn ensure_view_entities(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (view, modal) = {
            let st = self.model.read(cx);
            (st.view.clone(), st.modal)
        };

        match &view {
            View::Agent { id, initial_tab } => {
                if self.agent_view.as_ref().is_none_or(|(aid, _)| aid != id) {
                    let id_c = id.clone();
                    let tab = *initial_tab;
                    let m = self.model.clone();
                    let entity = cx.new(|cx| AgentView::new(id_c.clone(), tab, m, window, cx));
                    self.agent_view = Some((id.clone(), entity));
                }
            }
            _ => {
                self.agent_view = None;
            }
        }

        match &view {
            View::Race { id } => {
                if self.race_view.as_ref().is_none_or(|(rid, _)| rid != id) {
                    let id_c = id.clone();
                    let m = self.model.clone();
                    let entity = cx.new(|cx| RaceView::new(id_c.clone(), m, cx));
                    self.race_view = Some((id.clone(), entity));
                }
            }
            _ => {
                self.race_view = None;
            }
        }

        match &view {
            View::Bots { bot } => {
                if self.bots_view.is_none() {
                    let b = bot.clone();
                    let m = self.model.clone();
                    self.bots_view = Some(cx.new(|cx| BotsView::new(b, m, cx)));
                }
            }
            _ => self.bots_view = None,
        }

        match &view {
            View::Office => {
                if self.office_view.is_none() {
                    let m = self.model.clone();
                    self.office_view = Some(cx.new(|cx| OfficeView::new(m, cx)));
                }
            }
            _ => self.office_view = None,
        }

        match &view {
            View::Archive => {
                if self.archive_view.is_none() {
                    let m = self.model.clone();
                    self.archive_view = Some(cx.new(|cx| ArchiveView::new(m, cx)));
                }
            }
            _ => self.archive_view = None,
        }

        match &view {
            View::Spend => {
                if self.spend_view.is_none() {
                    let m = self.model.clone();
                    self.spend_view = Some(cx.new(|cx| SpendView::new(m, cx)));
                }
            }
            _ => self.spend_view = None,
        }

        match &view {
            View::Automations => {
                if self.automations_view.is_none() {
                    let m = self.model.clone();
                    self.automations_view = Some(cx.new(|cx| AutomationsView::new(m, cx)));
                }
            }
            _ => self.automations_view = None,
        }

        match &view {
            View::Settings => {
                if self.settings_view.is_none() {
                    let m = self.model.clone();
                    self.settings_view = Some(cx.new(|cx| SettingsView::new(m, cx)));
                }
            }
            _ => self.settings_view = None,
        }

        match modal {
            Some(Modal::NewTask) => {
                if self.modal_new.is_none() {
                    let m = self.model.clone();
                    self.modal_new = Some(cx.new(|cx| NewTaskModal::new(m, window, cx)));
                }
                self.modal_palette = None;
            }
            Some(Modal::Palette) => {
                if self.modal_palette.is_none() {
                    let m = self.model.clone();
                    self.modal_palette = Some(cx.new(|cx| PaletteModal::new(m, window, cx)));
                }
                self.modal_new = None;
            }
            None => {
                self.modal_new = None;
                self.modal_palette = None;
            }
        }

        let _ = PanelTab::Info;
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        let (shortcuts, modal, view) = {
            let st = self.model.read(cx);
            (st.settings.shortcuts.clone(), st.modal, st.view.clone())
        };
        if let Some(action) = action_for(&event.keystroke, &shortcuts) {
            match action {
                Action::Search => {
                    self.model.update(cx, |m, cx| {
                        m.modal = Some(Modal::Palette);
                        cx.notify();
                    });
                }
                Action::NewTask => {
                    self.model.update(cx, |m, cx| {
                        m.modal = Some(Modal::NewTask);
                        cx.notify();
                    });
                }
                Action::Jump => {
                    self.model.update(cx, |m, cx| m.jump_oldest(cx));
                }
                Action::Board => {
                    self.model.update(cx, |m, cx| m.open(View::Board, cx));
                }
                Action::Automations => {
                    self.model.update(cx, |m, cx| m.open(View::Automations, cx));
                }
                Action::TogglePanel => {}
            }
            cx.stop_propagation();
            return;
        }
        if event.keystroke.key == "escape"
            && modal.is_none()
            && matches!(view, View::Agent { .. } | View::Race { .. })
        {
            self.model.update(cx, |m, cx| m.open(View::Board, cx));
            cx.stop_propagation();
        }
    }
}

impl Render for RootWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(b) = self.bench.as_mut()
            && !b.reported
        {
            b.reported = true;
            let first_render_ms = b.t0.elapsed().as_secs_f64() * 1000.0;
            let daemon_ms = b.daemon_ms;
            let init_ms = b.init_ms;
            let compositor = b.compositor;
            let t0 = b.t0;
            cx.spawn(async move |_, cx: &mut AsyncApp| {
                cx.background_executor()
                    .timer(Duration::from_millis(500))
                    .await;
                let settled_ms = t0.elapsed().as_secs_f64() * 1000.0;
                print_bench_report(compositor, daemon_ms, init_ms, first_render_ms, settled_ms);
                cx.update(|cx| cx.quit());
            })
            .detach();
        }
        self.ensure_view_entities(window, cx);

        let (fresh, view, toasts, win_title) = {
            let st = self.model.read(cx);
            let fresh = st.loaded && st.projects.is_empty() && st.agents.is_empty();
            let view = st.view.clone();
            let agent_name = match &view {
                View::Agent { id, .. } => st.agents.get(id).map(|a| a.title.as_str()),
                _ => None,
            };
            let win_title = ui::titlebar::title_for_view(&view, agent_name);
            (fresh, view, st.toasts.clone(), win_title)
        };
        if self.last_title != win_title {
            window.set_window_title(&win_title);
            self.last_title = win_title.clone();
        }
        let mono = theme::font_mono(cx);

        let content = if fresh && view == View::Board {
            render_welcome(self.model.clone(), cx)
        } else {
            let main_panel = match &view {
                View::Board => render_board(self.model.clone(), cx),
                View::Agent { .. } => self
                    .agent_view
                    .as_ref()
                    .map(|(_, e)| e.clone().into_any_element())
                    .unwrap_or_else(|| div().flex_1().into_any_element()),
                View::Race { .. } => self
                    .race_view
                    .as_ref()
                    .map(|(_, e)| e.clone().into_any_element())
                    .unwrap_or_else(|| div().flex_1().into_any_element()),
                View::Bots { .. } => self
                    .bots_view
                    .as_ref()
                    .map(|e| e.clone().into_any_element())
                    .unwrap_or_else(|| div().flex_1().into_any_element()),
                View::Office => self
                    .office_view
                    .as_ref()
                    .map(|e| e.clone().into_any_element())
                    .unwrap_or_else(|| div().flex_1().into_any_element()),
                View::Archive => self
                    .archive_view
                    .as_ref()
                    .map(|e| e.clone().into_any_element())
                    .unwrap_or_else(|| div().flex_1().into_any_element()),
                View::Spend => self
                    .spend_view
                    .as_ref()
                    .map(|e| e.clone().into_any_element())
                    .unwrap_or_else(|| div().flex_1().into_any_element()),
                View::Automations => self
                    .automations_view
                    .as_ref()
                    .map(|e| e.clone().into_any_element())
                    .unwrap_or_else(|| div().flex_1().into_any_element()),
                View::Settings => self
                    .settings_view
                    .as_ref()
                    .map(|e| e.clone().into_any_element())
                    .unwrap_or_else(|| div().flex_1().into_any_element()),
            };

            div()
                .size_full()
                .flex()
                .flex_row()
                .when(view != View::Settings, |d| {
                    d.child(render_sidebar(self.model.clone(), cx))
                })
                .child(main_panel)
                .into_any_element()
        };

        let body = div()
            .size_full()
            .relative()
            .child(content)
            .when_some(self.modal_new.as_ref(), |d, modal| d.child(modal.clone()))
            .when_some(self.modal_palette.as_ref(), |d, modal| {
                d.child(modal.clone())
            })
            // Toasts
            .when(!toasts.is_empty(), |d| {
                d.child(
                    div()
                        .absolute()
                        .bottom(px(20.0))
                        .left_0()
                        .right_0()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(8.0))
                        .children(toasts.into_iter().enumerate().map(|(ti, t)| {
                            let tid = t.id;
                            let m_dim = self.model.clone();
                            div()
                                .px(px(16.0))
                                .py(px(10.0))
                                .rounded(px(12.0))
                                .bg(theme::s3())
                                .border_1()
                                .border_color(if t.error {
                                    theme::del()
                                } else {
                                    theme::line2()
                                })
                                .shadow_lg()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap(px(14.0))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(2.0))
                                        .child(
                                            div()
                                                .text_color(if t.error {
                                                    theme::del()
                                                } else {
                                                    theme::text()
                                                })
                                                .child(t.text),
                                        )
                                        .when_some(t.detail, |d, det| {
                                            d.child(
                                                div()
                                                    .font_family(mono.clone())
                                                    .text_size(px(12.0))
                                                    .text_color(theme::muted())
                                                    .child(det),
                                            )
                                        }),
                                )
                                .child(
                                    btn(("toast-x", ti), BtnKind::Ghost, true)
                                        .child("×")
                                        .on_click(move |_, _, cx| {
                                            m_dim.update(cx, |m, cx| m.dismiss(tid, cx));
                                        }),
                                )
                        })),
                )
            })
            .into_any_element();

        div()
            .size_full()
            .font_family(theme::font_sans(cx))
            .text_size(px(14.0))
            .on_key_down(cx.listener(Self::on_key_down))
            .child(ui::titlebar::wrap_window(window, cx, win_title, body))
    }
}

fn main() {
    let mut args: Vec<_> = std::env::args_os().collect();
    if args.get(1).is_some_and(|a| a == "cli") {
        args.remove(1);
        std::process::exit(orpheus_cli::run(args));
    }
    if args.get(1).is_some_and(|a| a == "daemon") {
        env::prepare_daemon();
        if let Err(e) = daemon_client::config().and_then(daemon::serve) {
            eprintln!("orpheus daemon: {e:#}");
            std::process::exit(1);
        }
        return;
    }

    let bench_mode = std::env::var_os("ORPHEUS_BENCH").is_some();
    let t0 = Instant::now();

    let cfg = match daemon_client::config() {
        Ok(cfg) => cfg,
        Err(e) => {
            eprintln!("orpheus: {e:#}");
            std::process::exit(1);
        }
    };
    let (client, outdated) = match daemon_client::connect(&cfg.data_dir) {
        Ok(res) => res,
        Err(e) => {
            eprintln!("orpheus: {e:#}");
            std::process::exit(1);
        }
    };
    let daemon_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let data_dir = cfg.data_dir;

    application().with_assets(assets::Assets).run(move |cx: &mut App| {
        theme::init_fonts(cx);
        ui::text_input::bind_keys(cx);

        let model = cx.new(|cx| AppModel::new(client, data_dir, outdated, cx));
        let init_ms = t0.elapsed().as_secs_f64() * 1000.0;
        let compositor = cx.compositor_name();
        let bench = bench_mode.then_some(BenchState {
            t0,
            daemon_ms,
            init_ms,
            compositor,
            reported: false,
        });
        let bounds = Bounds::centered(None, size(px(1360.0), px(860.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Orpheus".into()),
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(12.0), px(12.0))),
                }),
                app_id: Some("orpheus".into()),
                window_min_size: Some(size(px(860.0), px(560.0))),
                window_decorations: Some(WindowDecorations::Client),
                ..Default::default()
            },
            move |window, cx| {
                cx.new(|cx| RootWindow::new(model.clone(), bench, window, cx))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

fn print_bench_report(
    compositor: &str,
    daemon_ms: f64,
    init_ms: f64,
    first_render_ms: f64,
    settled_ms: f64,
) {
    let mut metrics = serde_json::Map::new();
    metrics.insert("compositor".into(), serde_json::json!(compositor));
    metrics.insert("daemon_ms".into(), serde_json::json!(daemon_ms));
    metrics.insert("init_ms".into(), serde_json::json!(init_ms));
    metrics.insert("first_render_ms".into(), serde_json::json!(first_render_ms));
    metrics.insert("settled_ms".into(), serde_json::json!(settled_ms));
    metrics.insert("pid".into(), serde_json::json!(std::process::id()));

    for path in ["/proc/self/status", "/proc/self/smaps_rollup"] {
        if let Ok(text) = std::fs::read_to_string(path) {
            for line in text.lines() {
                if let Some((k, rest)) = line.split_once(':') {
                    let key = k.trim();
                    if matches!(
                        key,
                        "VmRSS" | "VmHWM" | "VmSize" | "RssAnon" | "RssFile" | "RssShmem"
                            | "Pss" | "Rss" | "Private_Dirty" | "Private_Clean" | "Shared_Clean"
                            | "Shared_Dirty" | "Threads"
                    ) {
                        let val = rest.trim().strip_suffix(" kB").unwrap_or(rest.trim());
                        if let Ok(num) = val.trim().parse::<u64>() {
                            metrics.insert(key.into(), serde_json::json!(num));
                        }
                    }
                }
            }
        }
    }
    println!("ORPHEUS_BENCH_JSON={}", serde_json::Value::Object(metrics));
}
