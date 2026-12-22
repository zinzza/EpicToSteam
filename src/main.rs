#![windows_subsystem = "windows"]
mod client;
mod lang;
mod library;
mod steam;
use eframe::egui::*;
use lang::tr;
use library::Game;
use std::{
    path::PathBuf,
    sync::mpsc::{channel, Receiver},
};
use steam::Status;

const BG: Color32 = Color32::from_rgb(14, 17, 25);
const PANEL: Color32 = Color32::from_rgb(26, 31, 44);
const ACCENT: Color32 = Color32::from_rgb(118, 241, 201);
const DIM: Color32 = Color32::from_rgb(170, 181, 204);
const WHITE: Color32 = Color32::from_rgb(241, 246, 255);
const REMOVE: Color32 = Color32::from_rgb(255, 151, 147);

fn main() -> eframe::Result {
    eframe::run_native(
        "EpicToSteam",
        eframe::NativeOptions {
            viewport: ViewportBuilder::default()
                .with_icon(IconData {
                    rgba: include_bytes!(concat!(env!("OUT_DIR"), "/icon.rgba")).to_vec(),
                    width: 64,
                    height: 64,
                })
                .with_inner_size([1060., 720.])
                .with_min_inner_size([780., 560.]),
            ..Default::default()
        },
        Box::new(|cc| {
            let ctx = &cc.egui_ctx;
            configure(ctx);
            let mut app = App::default();
            app.refresh(ctx);
            Ok(Box::new(app))
        }),
    )
}
struct Row {
    game: Game,
    state: Status,
    checked: bool,
    cover: Option<TextureHandle>,
}
impl Row {
    fn enabled(&self, remove: bool) -> bool {
        self.state == if remove { Status::Managed } else { Status::New }
    }
    fn paint(&mut self, ui: &mut Ui, list: bool, remove: bool, w: f32) -> Response {
        let enabled = self.enabled(remove);
        let h = if list { 78. } else { w * 1.333 + 50. };
        let (rect, mut resp) = ui.allocate_exact_size(
            vec2(w, h),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        if enabled {
            resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            if resp.clicked() {
                self.checked = !self.checked;
            }
        }
        let p = ui.painter_at(rect);
        let origin = rect.min;
        let accent = if remove { REMOVE } else { ACCENT };
        let image = if list {
            Rect::from_min_size(origin + vec2(10., 7.), vec2(48., 64.))
        } else {
            Rect::from_min_size(origin, vec2(w, h - 50.))
        };
        p.rect_filled(
            rect,
            10.,
            if resp.hovered() && enabled {
                Color32::from_rgb(38, 47, 65)
            } else {
                PANEL
            },
        );
        if let Some(tex) = &self.cover {
            Image::new(tex).corner_radius(9.).paint_at(ui, image);
        } else {
            p.rect_filled(image, 9., Color32::from_rgb(37, 51, 71));
            p.text(
                image.center(),
                Align2::CENTER_CENTER,
                self.game.title.chars().next().unwrap_or('E'),
                FontId::proportional(if list { 22. } else { 56. }),
                ACCENT,
            );
        }
        let x = if list { 76. } else { 12. };
        let y = if list { 14. } else { h - 37. };
        let max = if list { w - 180. } else { w - 24. };
        let text =
            |value: &str, y: f32, size: f32, c: Color32| {
                let pos = origin + vec2(x, y);
                let galley = WidgetText::from(RichText::new(value).size(size).color(c))
                    .into_galley(ui, Some(TextWrapMode::Truncate), max, TextStyle::Body);
                p.galley(pos, galley, c);
            };
        text(&self.game.title, y, 16., WHITE);
        if list {
            text(&self.game.exe.display().to_string(), y + 27., 12., DIM);
        }
        let center = if list {
            rect.right_center() - vec2(if enabled { 75. } else { 32. }, 0.)
        } else {
            rect.right_top() + vec2(-26., 26.)
        };
        match self.state {
            Status::Existing | Status::Managed => steam_badge(&p, center),
            Status::Conflict => {
                p.circle_filled(center, 14., Color32::from_rgb(255, 198, 92));
                p.text(
                    center,
                    Align2::CENTER_CENTER,
                    "!",
                    FontId::proportional(18.),
                    BG,
                );
            }
            _ => (),
        }
        if enabled {
            let c = if list {
                rect.right_center() - vec2(29., 0.)
            } else {
                origin + vec2(23., 23.)
            };
            let r = Rect::from_center_size(c, vec2(23., 23.));
            p.rect_filled(r, 6., if self.checked { accent } else { BG });
            p.rect_stroke(
                r,
                6.,
                Stroke::new(1.4_f32, if self.checked { accent } else { WHITE }),
                StrokeKind::Inside,
            );
            if self.checked {
                p.line_segment(
                    [c + vec2(-6., 0.), c + vec2(-1., 5.)],
                    Stroke::new(2.5_f32, BG),
                );
                p.line_segment(
                    [c + vec2(-1., 5.), c + vec2(6., -5.)],
                    Stroke::new(2.5_f32, BG),
                );
                p.rect_stroke(rect, 10., Stroke::new(3.0_f32, accent), StrokeKind::Inside);
            }
        }
        resp.on_hover_text(format!(
            "{}\n{}\n{}",
            self.game.title,
            self.game.exe.display(),
            self.state.label()
        ))
    }
}

enum Notice {
    Info(String),
    Success(String),
    Error(String),
}
impl Notice {
    fn paint(&self, ui: &mut Ui) {
        let (message, color) = match self {
            Self::Info(s) => (s, DIM),
            Self::Success(s) => (s, ACCENT),
            Self::Error(s) => (s, Color32::from_rgb(255, 135, 140)),
        };
        // Keep both controls reachable even when an OS error contains a very long path.
        let width = ui.available_width().max(1.);
        let (rect, response) = ui.allocate_exact_size(vec2(width, 39.), Sense::hover());
        let mut job = text::LayoutJob::simple(
            message.clone(),
            FontId::proportional(13.),
            color,
            (width - 12.).max(1.),
        );
        job.wrap.max_rows = 2;
        job.halign = Align::Center;
        let galley = ui.painter().layout_job(job);
        let pos = rect.center() - galley.rect.center().to_vec2();
        ui.painter_at(rect).galley(pos, galley, color);
        response.on_hover_text(message);
    }
}

type Art = (usize, Game, Option<ColorImage>);
#[derive(Default)]
struct App {
    profiles: Vec<PathBuf>,
    profile: Option<usize>,
    rows: Vec<Row>,
    list: bool,
    filter: usize,
    remove: bool,
    prompt: Option<client::Prompt>,
    pending: Option<Receiver<anyhow::Result<client::Outcome>>>,
    #[cfg(test)]
    simulated_pid: Option<u32>,
    notice: Option<Notice>,
    rx: Option<Receiver<Art>>,
}
fn button(ui: &mut Ui, label: &str, on: bool) -> Response {
    ui.add(
        Button::new(RichText::new(label).color(if on { ACCENT } else { DIM }))
            .fill(if on {
                Color32::from_rgb(29, 62, 63)
            } else {
                PANEL
            })
            .corner_radius(8.),
    )
}
impl App {
    fn refresh(&mut self, ctx: &Context) {
        self.notice = None;
        self.rows.clear();
        self.rx = None;
        if let Err(e) = self.load(ctx) {
            self.notice = Some(Notice::Error(format!(
                "{} · {e:#}",
                tr("불러오기 실패", "Load failed")
            )));
        }
    }
    fn load(&mut self, ctx: &Context) -> anyhow::Result<()> {
        let prev = self.profile.and_then(|i| self.profiles.get(i)).cloned();
        self.profiles = library::profiles()?;
        self.profile = self
            .profiles
            .iter()
            .position(|p| Some(p) == prev.as_ref())
            .or((self.profiles.len() == 1).then_some(0));
        let Some(i) = self.profile else {
            self.notice = Some(Notice::Info(
                tr("Steam 프로필을 선택하세요", "Select a Steam profile").into(),
            ));
            return Ok(());
        };
        let entries = steam::read(&self.profiles[i])?;
        let games = library::scan()?;
        self.rows = games
            .iter()
            .map(|g| Row {
                game: g.clone(),
                checked: false,
                state: steam::status(&entries, g),
                cover: None,
            })
            .collect();
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut games = games;
            for i in 0..4 {
                for (idx, g) in games.iter_mut().enumerate() {
                    if library::prepare(g, i).is_err() {
                        g.images[i] = None;
                    }
                    let thumb = if i == 0 {
                        g.images[0]
                            .as_ref()
                            .and_then(|p| image::open(p).ok())
                            .map(|img| {
                                let img = img.thumbnail(420, 560).to_rgba8();
                                ColorImage::from_rgba_unmultiplied(
                                    [img.width() as usize, img.height() as usize],
                                    img.as_raw(),
                                )
                            })
                    } else {
                        None
                    };
                    if tx.send((idx, g.clone(), thumb)).is_err() {
                        return;
                    }
                    ctx.request_repaint();
                }
            }
        });
        Ok(())
    }
    fn clear(&mut self) {
        for r in &mut self.rows {
            r.checked = false
        }
    }
    fn ask(&mut self) {
        #[cfg(not(test))]
        let pid = client::current();
        #[cfg(test)]
        let pid: anyhow::Result<Option<u32>> = Ok(self.simulated_pid);
        match pid {
            Ok(pid) => self.prompt = Some(client::Prompt::new(pid)),
            Err(e) => self.notice = Some(Notice::Error(format!("{e:#}"))),
        }
    }
    fn finish(&mut self, ctx: &Context, result: anyhow::Result<client::Outcome>) {
        let chosen = self.rows.iter().filter(|r| r.checked).count();
        let outcome = result.unwrap_or_else(|err| client::Outcome {
            change: Err(err),
            restart: None,
        });
        let (mut message, mut error) = match outcome.change {
            Ok(n) => {
                self.refresh(ctx);
                (lang::complete(self.remove, chosen, n), false)
            }
            Err(e) => (
                format!("{} · {e:#}", tr("작업 보류", "Action blocked")),
                true,
            ),
        };
        if !error {
            if let Some(Notice::Error(e)) = &self.notice {
                message.push_str(&format!(" · {e}"));
                error = true;
            }
        }
        if let Some(Err(e)) = outcome.restart {
            message = format!(
                "{} · {message} · {e:#}",
                tr(
                    "Steam을 다시 실행하지 못했습니다",
                    "Steam could not restart"
                )
            );
            error = true;
        }
        self.notice = Some(if error {
            Notice::Error(message)
        } else {
            Notice::Success(message)
        });
    }
    fn show(&mut self, ctx: &Context) {
        if let Some(rx) = &self.pending {
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
            let result = match rx.try_recv() {
                Ok(out) => Some(out),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(_) => Some(Err(anyhow::anyhow!(tr(
                    "작업이 중단되었습니다. 새로고침하세요.",
                    "Operation interrupted. Please refresh."
                )))),
            };
            if let Some(out) = result {
                self.pending = None;
                self.finish(ctx, out);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
            }
        }
        if let Some(rx) = &self.rx {
            loop {
                match rx.try_recv() {
                    Ok((i, g, img)) => {
                        if let Some(im) = img {
                            self.rows[i].cover =
                                Some(ctx.load_texture(&g.title, im, TextureOptions::LINEAR));
                        }
                        self.rows[i].game = g;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => {
                        ctx.request_repaint_after(std::time::Duration::from_millis(120));
                        break;
                    }
                    Err(_) => {
                        self.rx = None;
                        break;
                    }
                }
            }
        }
        let remove = self.remove;
        let action = if remove {
            tr("등록 해제", "Remove from Steam")
        } else {
            tr("Steam에 등록", "Add to Steam")
        };
        let accent = if remove { REMOVE } else { ACCENT };
        let chosen = self.rows.iter().filter(|r| r.checked).count();
        TopBottomPanel::top("head")
            .frame(
                Frame::new()
                    .fill(BG)
                    .inner_margin(Margin::symmetric(28, 18)),
            )
            .show(ctx, |ui| {
                if self.pending.is_some() {
                    ui.disable();
                }
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(34., 34.), Sense::hover());
                    ui.painter().rect_filled(r, 9., ACCENT);
                    for i in 0..3 {
                        ui.painter().rect_filled(
                            Rect::from_min_size(
                                r.min + vec2(8., 8. + 7. * i as f32),
                                vec2(if i == 1 { 12. } else { 18. }, 4.),
                            ),
                            1.,
                            BG,
                        );
                    }
                    ui.label(RichText::new("EpicToSteam").size(21.).strong());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, tr("새로고침", "Refresh"), false).clicked() {
                            self.refresh(ctx)
                        }
                        let old = self.profile;
                        let account = |p: &PathBuf| {
                            format!(
                                "Steam  /  {}",
                                p.parent().unwrap().file_name().unwrap().to_string_lossy()
                            )
                        };
                        ComboBox::from_id_salt("account")
                            .selected_text(
                                old.map(|i| account(&self.profiles[i]))
                                    .unwrap_or(tr("Steam 프로필", "Steam profile").into()),
                            )
                            .show_ui(ui, |ui| {
                                for (i, p) in self.profiles.iter().enumerate() {
                                    ui.selectable_value(&mut self.profile, Some(i), account(p));
                                }
                            });
                        if old != self.profile {
                            self.refresh(ctx)
                        }
                    });
                });
            });
        TopBottomPanel::bottom("actions")
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(28, 17)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if self.pending.is_some() {
                        ui.disable();
                    }
                    let filter = self.filter;
                    let can = |r: &Row| r.enabled(remove) && visible(r, filter);
                    let mut all =
                        chosen > 0 && self.rows.iter().filter(|r| can(r)).all(|r| r.checked);
                    if ui
                        .checkbox(&mut all, tr("전체 선택", "Select all"))
                        .changed()
                    {
                        for r in &mut self.rows {
                            r.checked = can(r) && all
                        }
                    }
                    ui.label(
                        RichText::new(if lang::ko() {
                            format!("{chosen}개 선택")
                        } else {
                            format!("{chosen} selected")
                        })
                        .color(accent),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                chosen > 0 && (self.rx.is_none() || remove),
                                Button::new(RichText::new(action).color(BG).strong())
                                    .fill(accent)
                                    .min_size(vec2(148., 39.))
                                    .corner_radius(9.),
                            )
                            .clicked()
                        {
                            self.ask()
                        }
                        if let Some(notice) = &self.notice {
                            notice.paint(ui);
                        } else if self.rx.is_some() {
                            ui.spinner();
                            Notice::Info(tr("이미지 준비 중", "Preparing artwork").into())
                                .paint(ui);
                        }
                    });
                });
            });
        CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(Margin::symmetric(28, 8)))
            .show(ctx, |ui| {
                if self.pending.is_some() {
                    ui.disable();
                }
                let registered = self
                    .rows
                    .iter()
                    .filter(|r| matches!(r.state, Status::Managed | Status::Existing))
                    .count();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(tr("내 라이브러리", "My library"))
                            .size(27.)
                            .strong(),
                    );
                    ui.label(
                        RichText::new(if lang::ko() {
                            format!("  설치 {}   /   등록 {registered}", self.rows.len())
                        } else {
                            format!(
                                "  {} installed   /   {registered} in Steam",
                                self.rows.len()
                            )
                        })
                        .color(DIM),
                    );
                });
                ui.add_space(6.);
                ui.horizontal(|ui| {
                    for (i, label) in [
                        tr("전체", "All"),
                        tr("미등록", "Not added"),
                        tr("등록됨", "In Steam"),
                    ]
                    .iter()
                    .enumerate()
                    {
                        if button(ui, label, self.filter == i).clicked() {
                            self.filter = i;
                            self.remove = false;
                            self.clear();
                        }
                    }
                    if self.filter == 2
                        && button(
                            ui,
                            if self.remove {
                                tr("해제 취소", "Cancel removal")
                            } else {
                                tr("등록 해제 모드", "Remove shortcuts")
                            },
                            self.remove,
                        )
                        .clicked()
                    {
                        self.remove = !self.remove;
                        self.clear();
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if button(ui, tr("목록", "List"), self.list).clicked() {
                            self.list = true
                        }
                        if button(ui, tr("타일", "Grid"), !self.list).clicked() {
                            self.list = false
                        }
                    });
                });
                ui.add_space(7.);
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let w = (ui.available_width() - 12.).max(150.);
                        let cols = if self.list {
                            1
                        } else {
                            ((w + 16.) / 184.).floor().max(1.) as usize
                        };
                        let width = (w - 16. * (cols - 1) as f32) / cols as f32;
                        let mut shown: Vec<_> = self
                            .rows
                            .iter_mut()
                            .filter(|r| visible(r, self.filter))
                            .collect();
                        if shown.is_empty() {
                            ui.add_space(80.);
                            ui.vertical_centered(|ui| {
                                ui.colored_label(
                                    DIM,
                                    tr(
                                        "표시할 게임이 없습니다. 설치 상태와 필터를 확인하세요.",
                                        "No games to show. Check your installations and filters.",
                                    ),
                                );
                            });
                        }
                        for chunk in shown.chunks_mut(cols) {
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 16.;
                                for row in chunk {
                                    row.paint(ui, self.list, self.remove, width);
                                }
                            });
                        }
                    });
            });
        if self.pending.is_some() {
            Modal::new(Id::new("busy")).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(tr(
                        "작업 중입니다. 잠시 기다려 주세요.",
                        "Working. Please wait.",
                    ));
                });
            });
        } else if let Some(prompt) = self.prompt {
            self.dialog(ctx, chosen, accent, prompt);
        }
    }
    fn dialog(
        &mut self,
        ctx: &Context,
        chosen: usize,
        accent: Color32,
        mut prompt: client::Prompt,
    ) {
        let remove = self.remove;
        let panel = Frame::new()
            .fill(PANEL)
            .inner_margin(26)
            .corner_radius(18.)
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(55, 65, 87)));
        let result = Modal::new(Id::new("confirm"))
            .frame(panel)
            .backdrop_color(Color32::from_black_alpha(175))
            .show(ctx, |ui| {
                ui.set_width(420.);
                ui.horizontal(|ui| {
                    let (icon, _) = ui.allocate_exact_size(vec2(34., 34.), Sense::hover());
                    steam_badge(ui.painter(), icon.center());
                    ui.label(
                        RichText::new(if remove {
                            tr("Steam 등록 해제", "Remove from Steam")
                        } else {
                            tr("Steam 라이브러리에 추가", "Add to Steam library")
                        })
                        .color(WHITE)
                        .size(22.)
                        .strong(),
                    );
                });
                ui.add_space(9.);
                ScrollArea::vertical()
                    .max_height(188.)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for row in self.rows.iter().filter(|r| r.checked) {
                            let (rect, _) = ui.allocate_exact_size(
                                vec2(ui.available_width(), 96.),
                                Sense::hover(),
                            );
                            let p = ui.painter();
                            p.rect_filled(rect, 12., Color32::from_rgb(15, 20, 31));
                            let tile =
                                Rect::from_min_size(rect.min + vec2(12., 10.), vec2(57., 76.));
                            if let Some(tex) = &row.cover {
                                Image::new(tex).corner_radius(6.).paint_at(ui, tile);
                            } else {
                                p.rect_filled(tile, 6., Color32::from_rgb(43, 57, 76));
                                p.text(
                                    tile.center(),
                                    Align2::CENTER_CENTER,
                                    "E",
                                    FontId::proportional(24.),
                                    ACCENT,
                                );
                            }
                            let name = WidgetText::from(
                                RichText::new(&row.game.title)
                                    .size(18.)
                                    .strong()
                                    .color(WHITE),
                            )
                            .into_galley(
                                ui,
                                Some(TextWrapMode::Truncate),
                                rect.width() - 106.,
                                TextStyle::Body,
                            );
                            p.galley(rect.min + vec2(86., 22.), name, WHITE);
                            p.text(
                                rect.min + vec2(86., 55.),
                                Align2::LEFT_TOP,
                                "Epic Games",
                                FontId::proportional(14.),
                                DIM,
                            );
                        }
                    });
                ui.add_space(7.);
                if prompt.pid.is_some() {
                    let question = if remove {
                        tr(
                            "Steam을 종료하고 등록을 해제할까요?",
                            "Exit Steam and remove these shortcuts?",
                        )
                    } else {
                        tr(
                            "Steam을 종료하고 게임을 등록할까요?",
                            "Exit Steam and add the selected games?",
                        )
                    };
                    ui.label(RichText::new(question).size(16.).color(WHITE));
                    ui.checkbox(
                        &mut prompt.restart,
                        tr("작업 후 Steam 다시 실행", "Restart Steam afterwards"),
                    );
                }
                ui.label(
                    RichText::new(if remove {
                        tr(
                            "게임과 저장 데이터는 그대로 유지됩니다.",
                            "Your games and save files will be kept.",
                        )
                    } else {
                        tr(
                            "변경 전에 기존 바로가기 목록을 자동으로 백업합니다.",
                            "Your shortcuts will be backed up before any changes.",
                        )
                    })
                    .size(14.)
                    .color(DIM),
                );
                ui.add_space(14.);
                ui.horizontal(|ui| {
                    let cancel = ui
                        .add_sized(
                            [126., 44.],
                            Button::new(RichText::new(tr("취소", "Cancel")).size(15.).color(WHITE))
                                .fill(Color32::from_rgb(45, 53, 72))
                                .corner_radius(10.),
                        )
                        .clicked();
                    let label = if prompt.pid.is_some() {
                        if remove {
                            tr("Steam 종료 후 해제", "Exit Steam and remove").to_owned()
                        } else {
                            tr("Steam 종료 후 등록", "Exit Steam and add").to_owned()
                        }
                    } else if remove {
                        if lang::ko() {
                            format!("{chosen}개 등록 해제")
                        } else {
                            format!("Remove {}", lang::games(chosen))
                        }
                    } else {
                        if lang::ko() {
                            format!("{chosen}개 게임 추가")
                        } else {
                            format!("Add {}", lang::games(chosen))
                        }
                    };
                    let apply = ui
                        .add_sized(
                            [285., 44.],
                            Button::new(RichText::new(label).size(16.).strong().color(BG))
                                .fill(accent)
                                .corner_radius(10.),
                        )
                        .clicked();
                    (cancel, apply)
                })
                .inner
            });
        if result.inner.0 || result.should_close() {
            self.prompt = None;
            return;
        }
        if !result.inner.1 {
            self.prompt = Some(prompt);
            return;
        }
        self.prompt = None;
        let games: Vec<_> = self
            .rows
            .iter()
            .filter(|r| r.checked)
            .map(|r| r.game.clone())
            .collect();
        let Some(index) = self.profile else { return };
        if games.is_empty() {
            return;
        }
        let dir = self.profiles[index].clone();
        let (tx, rx) = channel();
        self.pending = Some(rx);
        self.notice = Some(Notice::Info(
            if prompt.pid.is_some() {
                tr(
                    "Steam 정상 종료 대기 중 · 최대 60초",
                    "Waiting for Steam to exit · up to 60 seconds",
                )
            } else {
                tr("라이브러리 변경 중", "Updating library")
            }
            .into(),
        ));
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let out = client::run(
                &client::Windows,
                prompt,
                std::time::Duration::from_secs(60),
                || steam::apply(&dir, &games, remove),
            );
            let _ = tx.send(out);
            ctx.request_repaint();
        });
    }
}
fn steam_badge(p: &Painter, c: Pos2) {
    let blue = Color32::from_rgb(23, 102, 181);
    p.circle_filled(c, 16., Color32::from_rgb(11, 36, 69));
    p.circle_filled(c, 14., blue);
    let a = c + vec2(-4., 5.);
    let b = c + vec2(5., -4.);
    p.line_segment([a, b], Stroke::new(5.0_f32, WHITE));
    p.circle_filled(b, 6., WHITE);
    p.circle_filled(b, 4., blue);
    p.circle_stroke(b, 2.9, Stroke::new(1.0_f32, WHITE));
    p.circle_filled(a, 4.7, WHITE);
    p.circle_filled(a, 3.6, blue);
    p.line_segment([c + vec2(-13., 1.), a], Stroke::new(4.0_f32, WHITE));
    p.circle_filled(a, 2.5, WHITE);
}
fn visible(r: &Row, f: usize) -> bool {
    match f {
        1 => r.state == Status::New,
        2 => matches!(r.state, Status::Managed | Status::Existing),
        _ => true,
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.show(ctx)
    }
}

fn configure(ctx: &Context) {
    ctx.set_theme(Theme::Dark);
    let mut fonts = FontDefinitions::default();
    if let Ok(data) = std::fs::read(
        PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("Fonts/malgun.ttf"),
    ) {
        fonts
            .font_data
            .insert("ko".into(), FontData::from_owned(data).into());
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "ko".into());
    }
    ctx.set_fonts(fonts);
    let mut v = Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = PANEL;
    v.selection.bg_fill = Color32::from_rgb(40, 92, 95);
    v.override_text_color = Some(WHITE);
    v.widgets.inactive.bg_fill = PANEL;
    v.widgets.inactive.weak_bg_fill = PANEL;
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.button_padding = vec2(14., 8.);
        s.spacing.item_spacing = vec2(9., 9.);
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(14.));
    });
}
#[cfg(test)]
mod gui_tests {
    use super::*;
    fn frame(app: &mut App, c: &Context, events: Vec<Event>) -> FullOutput {
        c.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1060., 720.))),
                system_theme: Some(Theme::Light),
                events,
                ..Default::default()
            },
            |ctx| app.show(ctx),
        )
    }
    fn click(app: &mut App, c: &Context, text: &str) {
        frame(app, c, vec![]);
        let out = frame(app, c, vec![]);
        let pos = out
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                Shape::Text(t) if t.galley.text() == text => Some(t.pos + t.galley.size() * 0.5),
                _ => None,
            })
            .unwrap_or_else(|| panic!("missing {text}"));
        for pressed in [true, false] {
            frame(
                app,
                c,
                vec![
                    Event::PointerMoved(pos),
                    Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    },
                ],
            );
        }
    }
    #[test]
    fn theme() {
        let ctx = Context::default();
        configure(&ctx);
        frame(&mut App::default(), &ctx, vec![]);
        assert!(ctx.style().visuals.dark_mode);
        assert_eq!(ctx.style().visuals.window_fill, PANEL);
    }
    #[test]
    fn badges_in_both_views() {
        let ctx = Context::default();
        configure(&ctx);
        let mut app = App::default();
        for state in [Status::New, Status::Managed, Status::Existing] {
            app.rows.push(Row {
                game: Game {
                    title: "Test".into(),
                    ..Default::default()
                },
                state,
                checked: false,
                cover: None,
            });
        }
        for list in [false, true] {
            app.list = list;
            frame(&mut app, &ctx, vec![]);
            let result = frame(&mut app, &ctx, vec![]);
            let icons=result.shapes.iter().filter(|shape|matches!(&shape.shape,Shape::Circle(c) if c.fill==Color32::from_rgb(23,102,181)&&c.radius==14.)).count();
            assert_eq!(icons, 2);
            assert!(!result.shapes.iter().any(|shape|matches!(&shape.shape, Shape::Text(t) if t.galley.text()==Status::Existing.label())));
        }
    }
    #[test]
    fn decline_steam_exit() {
        for ko in [false, true] {
            lang::TEST_LANG.set(Some(ko));
            for remove in [false, true] {
                let ctx = Context::default();
                configure(&ctx);
                let mut app = App {
                    remove,
                    filter: if remove { 2 } else { 0 },
                    simulated_pid: Some(42),
                    ..Default::default()
                };
                app.rows.push(Row {
                    game: Game {
                        title: "Example".into(),
                        ..Default::default()
                    },
                    checked: true,
                    cover: None,
                    state: if remove { Status::Managed } else { Status::New },
                });
                let action = if remove {
                    tr("등록 해제", "Remove from Steam")
                } else {
                    tr("Steam에 등록", "Add to Steam")
                };
                click(&mut app, &ctx, action);
                assert_eq!(app.prompt, Some(client::Prompt::new(Some(42))));
                click(
                    &mut app,
                    &ctx,
                    tr("작업 후 Steam 다시 실행", "Restart Steam afterwards"),
                );
                assert!(!app.prompt.unwrap().restart);
                let screen = frame(&mut app, &ctx, vec![]);
                let approval = if remove {
                    tr("Steam 종료 후 해제", "Exit Steam and remove")
                } else {
                    tr("Steam 종료 후 등록", "Exit Steam and add")
                };
                assert!(screen
                    .shapes
                    .iter()
                    .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()==approval)));
                click(&mut app, &ctx, tr("취소", "Cancel"));
                assert!(app.prompt.is_none() && app.pending.is_none() && app.rows[0].checked);
                click(&mut app, &ctx, action);
                assert!(app.prompt.unwrap().restart);
                frame(&mut app, &ctx, vec![]);
                frame(
                    &mut app,
                    &ctx,
                    vec![Event::Key {
                        key: Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    }],
                );
                assert!(app.prompt.is_none() && app.pending.is_none() && app.rows[0].checked);
            }
        }
        lang::TEST_LANG.set(None);
    }

    #[test]
    fn views_and_cancel() {
        for korean in [true, false] {
            lang::TEST_LANG.set(Some(korean));
            check_flow();
        }
        lang::TEST_LANG.set(None);
    }

    #[test]
    fn footer_layout_and_language() {
        for korean in [true, false] {
            lang::TEST_LANG.set(Some(korean));
            let ctx = Context::default();
            configure(&ctx);
            let mut app = App::default();
            let count = if korean { "0개 선택" } else { "0 selected" };
            let action = if korean {
                "Steam에 등록"
            } else {
                "Add to Steam"
            };
            for w in [780., 1060.] {
                for error in [true, false] {
                    let message = if error {
                        format!("{} {}", tr("작업 보류", "Action blocked"), "a".repeat(500))
                    } else {
                        lang::complete(false, 1, 4)
                    };
                    app.notice = Some(if error {
                        Notice::Error(message.clone())
                    } else {
                        Notice::Success(message.clone())
                    });
                    let mut draw = || {
                        ctx.run(
                            RawInput {
                                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 560.))),
                                ..Default::default()
                            },
                            |ctx| app.show(ctx),
                        )
                    };
                    draw();
                    let out = draw();
                    let find = |value: &str| {
                        out.shapes
                            .iter()
                            .find_map(|shape| match &shape.shape {
                                Shape::Text(t) if t.galley.text() == value => Some(t),
                                _ => None,
                            })
                            .unwrap_or_else(|| panic!("missing {value}"))
                    };
                    let label = find(&message);
                    let bounds = label.galley.rect.translate(label.pos.to_vec2());
                    assert!(bounds.left() > find(count).visual_bounding_rect().right());
                    assert!(bounds.right() < find(action).visual_bounding_rect().left());
                    assert!(bounds.top() > 480. && bounds.bottom() <= 560.);
                    assert!(label.galley.rows.len() <= 2);
                    assert_eq!(label.galley.elided, error);
                    assert_eq!(
                        label.galley.job.sections[0].format.color,
                        if error {
                            Color32::from_rgb(255, 135, 140)
                        } else {
                            ACCENT
                        }
                    );
                    if !korean {
                        assert!(out.shapes.iter().all(|s|!matches!(&s.shape,Shape::Text(t) if t.galley.text().chars().any(|c|('가'..='힣').contains(&c)))));
                    }
                }
            }
        }
        lang::TEST_LANG.set(None);
    }

    fn check_flow() {
        let ctx = Context::default();
        configure(&ctx);
        let mut app = App::default();
        for (title, state) in [
            ("Alpha", Status::New),
            ("Beta", Status::Managed),
            ("Gamma", Status::Existing),
        ] {
            app.rows.push(Row {
                game: Game {
                    title: title.into(),
                    ..Default::default()
                },
                state,
                checked: false,
                cover: None,
            });
        }
        click(&mut app, &ctx, "Alpha");
        assert!(app.rows[0].checked);
        click(&mut app, &ctx, tr("목록", "List"));
        assert!(app.list && app.rows[0].checked);
        click(&mut app, &ctx, "Beta");
        assert!(!app.rows[1].checked);
        click(&mut app, &ctx, tr("Steam에 등록", "Add to Steam"));
        assert!(app.prompt.is_some());
        frame(&mut app, &ctx, vec![]);
        let screen = frame(&mut app, &ctx, vec![]);
        let heading = if lang::ko() {
            "Steam 라이브러리에 추가"
        } else {
            "Add to Steam library"
        };
        assert!(screen
            .shapes
            .iter()
            .any(|s| matches!(&s.shape,Shape::Text(t) if t.galley.text()==heading)));
        click(&mut app, &ctx, tr("취소", "Cancel"));
        assert!(app.prompt.is_none());
        click(&mut app, &ctx, tr("등록됨", "In Steam"));
        assert_eq!(app.filter, 2);
        click(&mut app, &ctx, tr("등록 해제 모드", "Remove shortcuts"));
        click(&mut app, &ctx, "Beta");
        assert!(app.rows[1].checked);
        click(&mut app, &ctx, "Gamma");
        assert!(!app.rows[2].checked);
        click(&mut app, &ctx, tr("타일", "Grid"));
        assert!(!app.list);
    }
}
