//! 読むプラグインの本を、本体の窓の中に映す（プラグインの `view` 命令）。
//!
//! プラグインは画面を出さないブラウザで本を開き、描かれた画面を送ってくる。本体はそれを
//! 本の表示場所に映すだけで、保存も、文字の読み取りも、表紙やサムネイルへの使い回しもしない
//! （DRM のかかった本の中身を取り出さないため。テクスチャは1枚を上書きして使う）。
//! キー・マウス・ゲームパッドの操作は、本を読んでいるときと同じく本体の設定で動作に直し、
//! ページを動かすものはその名前をプラグインに送る。

use super::MangaReader;
use super::thumbnails::ShelfSource;
use crate::config::{MangaAction, MouseButton, MouseGesture, PageViewOptions};
use crate::engine::history::{HistoryEntry, RemoteBook};
use crate::engine::plugin::{ViewProcess, spawn_view};
use crate::engine::thumbnail::RemoteRef;
use crate::localize::tr;
use eframe::egui;
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::process::ChildStdout;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 本を閉じたときに、プラグインが終わるのを待つ時間。過ぎたら、起動したブラウザごと止める
const STOP_GRACE: Duration = Duration::from_secs(5);
/// MangaReeda を終えるときに待つ時間（終わる前に後始末を済ませる）
pub(super) const EXIT_GRACE: Duration = Duration::from_secs(2);

/// 届いた画面の置き場。最新の1枚だけを持ち、描いていないあいだに届いた古い画面は上書きして捨てる
type FrameSlot = Arc<Mutex<Option<(egui::ColorImage, [f32; 2])>>>;

/// リーダーのバナーを出すためにクリックする、上端と下端の帯の高さ（表示場所の高さに対する割合）
const CHROME_BAND: f32 = 0.1;
/// 読むプラグインの画面の表示倍率（設定の web_view_zoom）の範囲と、1回で変える量
const ZOOM_MIN: f32 = 0.5;
const ZOOM_MAX: f32 = 2.0;
const ZOOM_STEP: f32 = 0.1;
/// 左クリックのあと、この間に出てきたマウスの動作は、そのクリックから出たものとみなす
/// （ダブルクリックを待つあいだ、クリックの動作は遅れて出てくる）
const TAP_WINDOW: Duration = Duration::from_secs(1);

/// プラグインから届いた、画面のほかの知らせ（画面は `FrameSlot` に置く）
enum ViewEvent {
    /// リーダーのバナー（ツールバーと進み具合）が出た・消えた
    Chrome(bool),
    /// 今のページと総ページ数（1 から数える）
    Page([usize; 2]),
    /// 本を閉じた（リーダーでライブラリに戻った）
    Closed,
    Error(String),
}

pub(super) struct WebView {
    process: Option<ViewProcess>,
    events: Receiver<ViewEvent>,
    /// 届いた最新の画面（画面の大きさは、ブラウザの見かけの大きさ。論理ピクセル）
    frame: FrameSlot,
    texture: Option<egui::TextureHandle>,
    /// いま映している画面の、ブラウザでの大きさ（クリックの位置を直すのに使う）
    frame_size: [f32; 2],
    /// 閉じたときに戻る一覧
    shelf: ShelfSource,
    single: bool,
    /// リーダーのバナーが出ているか。出ているあいだは、クリックをそのままリーダーに送る
    chrome: bool,
    /// 最後にプラグインに伝えた、表示場所の大きさと倍率
    sent_size: Option<([u32; 2], f32)>,
    /// 最後にプラグインに伝えた、縦スクロールで読むか（MangaReeda の縦スクロール表示に合わせる）
    vertical: bool,
    /// 今のページと総ページ数（プラグインが知らせたもの。まだ届いていなければ None）
    pub(super) page: Option<[usize; 2]>,
    /// ツールバーのシークバーで選んでいるページ。ドラッグのあいだと、飛んだ先の位置が届くまで持つ
    pub(super) seek: Option<usize>,
    /// 最後に左クリックした時刻と位置（クリックから出た動作を、その位置と一緒に送るため。
    /// ダブルクリックを待つあいだにポインターを動かしても、クリックした位置で判定する）
    last_left_click: Option<(Instant, egui::Pos2)>,
    /// まだ履歴に記録していない、この本。開けたとわかったら記録する
    /// （ページの位置が届いたとき。届かないまま閉じたら、画面が映っていてエラーが無ければ閉じるとき）
    unrecorded: Option<RemoteBook>,
    /// プラグインがエラーを知らせてきた
    failed: bool,
}

impl WebView {
    fn send(&mut self, value: Value) {
        if let Some(process) = self.process.as_mut() {
            let _ = writeln!(process.stdin, "{value}");
            let _ = process.stdin.flush();
        }
    }

    /// プラグインに終わるよう頼み、終わるのを `grace` まで待つ。過ぎたら、起動したブラウザごと止める
    pub(super) fn shut_down(mut self, grace: Duration) {
        self.send(json!({"quit": true}));
        if let Some(process) = self.process.take() {
            process.stop(grace);
        }
    }
}

impl Drop for WebView {
    /// プラグインに終わるよう頼み、終わらなければ止める（画面を止めないよう、待つのは別のスレッドで）
    fn drop(&mut self) {
        self.send(json!({"quit": true}));
        if let Some(process) = self.process.take() {
            std::thread::spawn(move || process.stop(STOP_GRACE));
        }
    }
}

/// プラグインの出力を読み、画面を画像に直して送る。画像はここでも保存しない
fn read_events(stdout: ChildStdout, ctx: egui::Context, frame: FrameSlot) -> Receiver<ViewEvent> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        use base64::Engine;
        for line in BufReader::new(stdout).lines() {
            let Ok(line) = line else { break };
            let Ok(value) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let event = if let Some(data) = value["frame"].as_str() {
                let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data) else {
                    continue;
                };
                let Ok(image) = image::load_from_memory_with_format(&bytes, image::ImageFormat::Jpeg)
                else {
                    continue;
                };
                let image = image.to_rgba8();
                let size = [image.width() as usize, image.height() as usize];
                let color = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
                let width = value["width"].as_f64().unwrap_or(size[0] as f64) as f32;
                let height = value["height"].as_f64().unwrap_or(size[1] as f64) as f32;
                if let Ok(mut slot) = frame.lock() {
                    *slot = Some((color, [width, height]));
                }
                ctx.request_repaint();
                continue;
            } else if let Some(chrome) = value["chrome"].as_bool() {
                ViewEvent::Chrome(chrome)
            } else if let (Some(current), Some(total)) =
                (value["page"][0].as_u64(), value["page"][1].as_u64())
                && current >= 1
                && total >= current
            {
                ViewEvent::Page([current as usize, total as usize])
            } else if value["closed"].as_bool() == Some(true) {
                ViewEvent::Closed
            } else if let Some(error) = value["error"].as_str() {
                ViewEvent::Error(error.to_owned())
            } else {
                continue;
            };
            if tx.send(event).is_err() {
                return;
            }
            ctx.request_repaint();
        }
        // プラグインが終わった
        let _ = tx.send(ViewEvent::Closed);
        ctx.request_repaint();
    });
    rx
}

/// 動作のうち、プラグインに名前で送るもの（ページを動かす操作）
fn plugin_action_name(action: MangaAction) -> Option<&'static str> {
    Some(match action {
        MangaAction::NextPage | MangaAction::ScrollNextPage => "next_page",
        MangaAction::PrevPage | MangaAction::ScrollPrevPage => "prev_page",
        MangaAction::OneNextPage => "one_next_page",
        MangaAction::OnePrevPage => "one_prev_page",
        MangaAction::FirstPage => "first_page",
        MangaAction::LastPage => "last_page",
        // 縦スクロールのときのスクロール（プラグインは、見開きのときは何もしない）
        MangaAction::SlideImageDown | MangaAction::ScrollDown => "scroll_down",
        MangaAction::SlideImageUp | MangaAction::ScrollUp => "scroll_up",
        _ => return None,
    })
}

impl MangaReader {
    /// 履歴に並べるプラグインの本か。プラグインが無くなった本と、別のアカウントで読んだ本は並べない
    pub(super) fn shows_remote_history(&self, book: &RemoteBook) -> bool {
        self.plugins.is_reader(&book.plugin)
            && (book.account.is_none()
                || self
                    .plugins
                    .known_account(&book.plugin)
                    .is_none_or(|known| known == &book.account))
    }

    /// メニューに出す履歴。並べないプラグインの本（別のアカウントで読んだ本など）は除く
    pub(super) fn recent_history(&self) -> impl Iterator<Item = &HistoryEntry> {
        self.history.entries.iter().filter(|entry| {
            entry
                .remote
                .as_ref()
                .is_none_or(|book| self.shows_remote_history(book))
        })
    }

    /// 履歴のメニューで選んだ冊を開く。手元の冊はしおりから、プラグインの本は窓の中で
    pub(super) fn open_history_entry(&mut self, entry: HistoryEntry, ctx: &egui::Context) {
        match &entry.remote {
            Some(book) => self.open_remote_history(book, ctx),
            None if entry.path.exists() => self.open_source(entry.path, ctx),
            None => self.show_fading_error(tr("error.history_missing")),
        }
    }

    /// 履歴から、窓の中で読むプラグインの本を開く
    pub(super) fn open_remote_history(&mut self, book: &RemoteBook, ctx: &egui::Context) {
        if !self.plugins.is_reader(&book.plugin) {
            self.show_fading_error(tr("error.history_missing"));
            return;
        }
        let remote = RemoteRef {
            plugin: book.plugin.clone(),
            id: book.id.clone(),
            title: book.title.clone(),
            cover_url: book.cover_url.clone(),
        };
        self.open_web_view(&remote, ctx);
    }

    /// 読むプラグインの本を、この窓の中で開く。開けたら履歴の先頭に入れる
    pub(super) fn open_web_view(&mut self, book: &RemoteRef, ctx: &egui::Context) {
        let (plugin, id) = (book.plugin.as_str(), book.id.as_str());
        let Some(manifest) = self.plugins.manifest(plugin).cloned() else {
            return;
        };
        let shelf = self
            .shelf_source()
            .unwrap_or_else(|| ShelfSource::Plugin(plugin.to_owned(), String::new()));
        let single = self.config.page_view_options == PageViewOptions::Single;
        let vertical = self.config.page_view_options == PageViewOptions::TopDown;
        let (size, scale) = view_metrics(
            ctx.content_rect().size(),
            ctx.pixels_per_point(),
            self.config.web_view_zoom,
        );
        let request = json!({
            "credentials": self.plugins.credentials_for(&manifest),
            "size": size,
            "scale": scale,
            "single": single,
            "vertical": vertical,
        });
        match spawn_view(&manifest, &request, id) {
            Ok((process, stdout)) => {
                // 開いていた手元の冊は閉じる（読んでいた位置は履歴に残る）。開いたままだと、
                // 終えるときにその冊が記録し直され、この本より新しいことになってしまう
                self.close_book();
                self.thumbnails = None;
                let frame = FrameSlot::default();
                self.web_view = Some(WebView {
                    process: Some(process),
                    events: read_events(stdout, ctx.clone(), frame.clone()),
                    frame,
                    texture: None,
                    frame_size: [0.0, 0.0],
                    shelf,
                    single,
                    chrome: false,
                    sent_size: None,
                    vertical,
                    page: None,
                    seek: None,
                    last_left_click: None,
                    unrecorded: Some(RemoteBook {
                        plugin: plugin.to_owned(),
                        id: id.to_owned(),
                        title: book.title.clone(),
                        cover_url: book.cover_url.clone(),
                        account: None,
                    }),
                    failed: false,
                });
            }
            Err(error) => {
                self.show_fading_error(&format!("{}: {}", manifest.name, error.message()));
            }
        }
    }

    /// 窓の中で読んでいる本の、`page` ページ（1 から数える）に飛ぶ。
    /// 位置が届くまで、ツールバーは選んだページを出しておく
    pub(super) fn web_view_go_to_page(&mut self, page: usize) {
        if let Some(view) = self.web_view.as_mut() {
            if view.page.is_some_and(|[current, _]| current == page) {
                view.seek = None;
            } else {
                view.seek = Some(page);
                view.send(json!({"go_to_page": page}));
            }
        }
    }

    /// 窓の中で読むのをやめ、来た一覧に戻る
    pub(super) fn leave_web_view(&mut self) {
        if let Some(mut view) = self.web_view.take() {
            self.record_if_shown(&mut view);
            let shelf = view.shelf.clone();
            drop(view);
            self.toggle_book_list(shelf);
        }
    }

    /// 窓の中で読んだ本を履歴の先頭に入れる。アカウントは、記録するときに知っているもの
    fn record_remote_book(&mut self, mut book: RemoteBook) {
        book.account = self.plugins.known_account(&book.plugin).cloned().flatten();
        self.history.record_remote(book);
        self.save_history();
    }

    /// 閉じるときに、まだ記録していない本を、画面が映っていてエラーが無ければ記録する
    /// （ページの位置を知らせてこない本のため）
    pub(super) fn record_if_shown(&mut self, view: &mut WebView) {
        if !view.failed
            && view.texture.is_some()
            && let Some(book) = view.unrecorded.take()
        {
            self.record_remote_book(book);
        }
    }

    /// 窓の中で読んでいる本を描き、動作を受け取る。受け取った動作は `action` から消す
    /// （全画面や終了など、本体が受け持つものは残す）
    pub(super) fn render_web_view(&mut self, ctx: &egui::Context, action: &mut MangaAction) {
        // 届いたもの。画面は最新のものだけを映す
        let mut leave = false;
        let mut error = None;
        let mut opened = None;
        if let Some(view) = self.web_view.as_mut() {
            let latest = view.frame.lock().ok().and_then(|mut slot| slot.take());
            loop {
                match view.events.try_recv() {
                    Ok(ViewEvent::Chrome(chrome)) => view.chrome = chrome,
                    Ok(ViewEvent::Page(page)) => {
                        view.page = Some(page);
                        view.seek = None;
                        // 本を開けた
                        opened = opened.or(view.unrecorded.take());
                    }
                    Ok(ViewEvent::Closed) | Err(TryRecvError::Disconnected) => {
                        leave = true;
                        break;
                    }
                    Ok(ViewEvent::Error(message)) => {
                        view.failed = true;
                        error = Some(message);
                    }
                    Err(TryRecvError::Empty) => break,
                }
            }
            if let Some((image, size)) = latest {
                view.frame_size = size;
                match &mut view.texture {
                    Some(texture) => texture.set(image, egui::TextureOptions::LINEAR),
                    None => {
                        view.texture =
                            Some(ctx.load_texture("web-view", image, egui::TextureOptions::LINEAR));
                    }
                }
            }
        }
        if let Some(message) = error {
            self.show_fading_error(&message);
        }
        if let Some(book) = opened {
            self.record_remote_book(book);
        }
        if leave {
            self.leave_web_view();
            return;
        }

        // Ctrl +／−／0 は、egui がフレームの最後に画面全体（一覧なども）を拡大する前に受け取り、
        // 本の画面の表示倍率だけを変える
        let zoom_keys = ctx.input_mut(|i| {
            if i.consume_shortcut(&egui::gui_zoom::kb_shortcuts::ZOOM_RESET) {
                Some(None)
            } else if i.consume_shortcut(&egui::gui_zoom::kb_shortcuts::ZOOM_IN)
                || i.consume_shortcut(&egui::gui_zoom::kb_shortcuts::ZOOM_IN_SECONDARY)
            {
                Some(Some(ZOOM_STEP))
            } else if i.consume_shortcut(&egui::gui_zoom::kb_shortcuts::ZOOM_OUT) {
                Some(Some(-ZOOM_STEP))
            } else {
                None
            }
        });
        if let Some(step) = zoom_keys {
            self.change_web_view_zoom(step);
        }

        // 描く。マウスの操作は、本を読んでいるときと同じく、MangaReeda のマウスの設定で動作に直す
        let pixels_per_point = ctx.pixels_per_point();
        let zoom = self.config.web_view_zoom;
        let mut forward_click = None;
        let mut toggle_chrome = false;
        // 位置つきで送るもの: 位置（画面の論理ピクセル）と、その位置が本の表示だったときに行うこと。
        // 本の表示でなければ（読み終わりのトレイや広告など）、プラグインはそこをクリックする
        let mut tap: Option<([f32; 2], Value)> = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(egui::Color32::BLACK))
            .show(ctx, |ui| {
                let rect = ui.available_rect_before_wrap();
                let response = ui.interact(
                    rect,
                    ui.id().with("web_view"),
                    egui::Sense::click_and_drag(),
                );
                let chrome = self.web_view.as_ref().is_some_and(|view| view.chrome);
                let left_click = response
                    .clicked_by(egui::PointerButton::Primary)
                    .then(|| response.interact_pointer_pos())
                    .flatten();
                // 上端か下端の帯のクリックは、リーダーのバナーを出す（Cloud Reader は真ん中のクリックで出す）
                let band = rect.height() * CHROME_BAND;
                let band_click = !chrome
                    && left_click.is_some_and(|pos| pos.y < rect.top() + band || pos.y > rect.bottom() - band);
                // 左クリックの時刻と位置を覚える。左以外のボタンを押したら捨てる
                // （そのボタンから出た動作を、左クリックのものと取り違えないように）
                let other_click = [
                    egui::PointerButton::Secondary,
                    egui::PointerButton::Middle,
                    egui::PointerButton::Extra1,
                    egui::PointerButton::Extra2,
                ]
                .into_iter()
                .any(|button| ctx.input(|i| i.pointer.button_pressed(button)));
                if let Some(view) = self.web_view.as_mut() {
                    if let Some(pos) = left_click {
                        view.last_left_click = Some((Instant::now(), pos));
                    } else if other_click {
                        view.last_left_click = None;
                    }
                }
                // 左クリックから出た、ページを動かす動作と、その位置
                let mut tap_action = None;
                if band_click {
                    toggle_chrome = true;
                } else if !chrome
                    && self.binding_action.is_none()
                    && *action == MangaAction::None
                    && let Some(mouse_action) = self.collect_mouse_action(&response, ctx)
                {
                    *action = mouse_action;
                    let scrolled = ctx.input(|i| i.raw_scroll_delta != egui::Vec2::ZERO);
                    if let Some(name) = plugin_action_name(mouse_action)
                        && !scrolled
                        && let Some(view) = self.web_view.as_mut()
                        && let Some((time, pos)) = view.last_left_click.take()
                        && time.elapsed() < TAP_WINDOW
                    {
                        tap_action = Some((pos, name));
                    }
                }
                // バナーが出ているあいだと、左クリックに動作を割り当てていないときは、クリックをリーダーに送る
                // （進み具合のバーや文字の設定などを使えるように）
                let click_to_reader = chrome
                    || self.get_mouse_action(MouseGesture::Click(MouseButton::Button1))
                        == MangaAction::None;
                // 縦スクロール表示を切り替えたら（メニューや設定画面から）、リーダーの設定も揃える
                let vertical = self.config.page_view_options == PageViewOptions::TopDown;
                let Some(view) = self.web_view.as_mut() else {
                    return;
                };
                if view.vertical != vertical {
                    view.vertical = vertical;
                    view.send(json!({"vertical": vertical}));
                }
                // 表示場所の大きさか表示倍率が変わったら、プラグインのブラウザの大きさも合わせる
                let (size, scale) = view_metrics(rect.size(), pixels_per_point, zoom);
                if view.sent_size != Some((size, scale)) && size[0] > 0 && size[1] > 0 {
                    view.sent_size = Some((size, scale));
                    view.send(json!({"size": size, "scale": scale}));
                }
                let Some(texture) = &view.texture else {
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        tr("plugin.web_view_loading"),
                        egui::FontId::proportional(18.0),
                        egui::Color32::from_gray(200),
                    );
                    return;
                };
                // 縦横比を保って、表示場所の中央に置く（単ページの縦長の画面も中央に来る）
                let [width, height] = view.frame_size;
                let scale = (rect.width() / width.max(1.0)).min(rect.height() / height.max(1.0));
                let image_rect =
                    egui::Rect::from_center_size(rect.center(), egui::vec2(width, height) * scale);
                ui.painter().image(
                    texture.id(),
                    image_rect,
                    egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
                let to_frame = |pos: egui::Pos2| {
                    [(pos.x - image_rect.left()) / scale, (pos.y - image_rect.top()) / scale]
                };
                if click_to_reader
                    && !band_click
                    && let Some(pos) = left_click
                    && image_rect.contains(pos)
                {
                    forward_click = Some(to_frame(pos));
                }
                // 帯のクリックと、左クリックから出たページの動作は、位置つきで送る
                // （下端に出る広告など、本の表示でないものはクリックできるように）
                if band_click
                    && let Some(pos) = left_click
                    && image_rect.contains(pos)
                {
                    toggle_chrome = false;
                    tap = Some((to_frame(pos), json!({"toggle_chrome": true})));
                }
                if let Some((pos, name)) = tap_action
                    && image_rect.contains(pos)
                {
                    *action = MangaAction::None;
                    tap = Some((to_frame(pos), json!({"action": name})));
                }
            });
        if let Some(view) = self.web_view.as_mut() {
            if let Some([x, y]) = forward_click {
                view.send(json!({"click": [x, y]}));
            }
            if toggle_chrome {
                view.send(json!({"toggle_chrome": true}));
            }
            if let Some(([x, y], mut command)) = tap {
                command["tap"] = json!([x, y]);
                view.send(command);
            }
        }

        // 動作（キー・マウス・ゲームパッド）
        *action = self.route_web_view_action(*action);
    }

    /// 本の画面の表示倍率を `step` だけ変える（None なら 1 に戻す）。覚えておき、倍率を知らせる。
    /// 次に描くときに、プラグインのブラウザの大きさに反映される
    fn change_web_view_zoom(&mut self, step: Option<f32>) {
        let now = self.config.web_view_zoom;
        let next = match step {
            Some(step) => ((now + step).clamp(ZOOM_MIN, ZOOM_MAX) * 10.0).round() / 10.0,
            None => 1.0,
        };
        if (next - now).abs() > f32::EPSILON {
            self.config.web_view_zoom = next;
            self.save_settings();
        }
        self.show_fading_error(&format!("{} {}%", tr("plugin.web_view_zoom"), (next * 100.0).round()));
    }

    /// 窓の中で読んでいるときの動作を振り分ける。キー・マウス・ゲームパッドのほか、メニューからの
    /// 動作もここを通す（読んでいた別の本を動かさないように）。本体がそのまま行う動作（全画面・終了など）
    /// を返し、窓の中の表示が受け持ったものは None を返す
    pub(super) fn route_web_view_action(&mut self, action: MangaAction) -> MangaAction {
        if self.web_view.is_none() {
            return action;
        }
        match action {
            // 表紙サムネイルは、来た一覧（Kindle のライブラリなど）に戻る
            MangaAction::CloseBook | MangaAction::CoverThumbnails => {
                self.leave_web_view();
                MangaAction::None
            }
            MangaAction::ToggleAutoPageLayout => {
                if let Some(view) = self.web_view.as_mut() {
                    view.single = !view.single;
                    let single = view.single;
                    view.send(json!({"single": single}));
                    self.show_fading_error(tr(if single {
                        "settings.page_view.single"
                    } else {
                        "settings.page_view.double_rl"
                    }));
                }
                MangaAction::None
            }
            // 拡大・縮小は、本の画面の表示倍率を変える
            MangaAction::ZoomIn => {
                self.change_web_view_zoom(Some(ZOOM_STEP));
                MangaAction::None
            }
            MangaAction::ZoomOut => {
                self.change_web_view_zoom(Some(-ZOOM_STEP));
                MangaAction::None
            }
            // 本体が受け持つもの
            MangaAction::FullScreen | MangaAction::QuitApp | MangaAction::None => action,
            // 別のものを開くときは、窓の中で読むのをやめてから
            MangaAction::OpenFile | MangaAction::ShowHistory | MangaAction::ShowFavorites => {
                self.web_view = None;
                action
            }
            other => {
                if let Some(name) = plugin_action_name(other)
                    && let Some(view) = self.web_view.as_mut()
                {
                    view.send(json!({"action": name}));
                }
                MangaAction::None
            }
        }
    }
}

/// プラグインのブラウザに伝える、見かけの大きさ（CSS ピクセル）と倍率。表示倍率 `zoom` が 1 より
/// 小さいと、同じ画面により広いページを描かせる（文字が小さくなる）。撮った画面のピクセル数は変わらない
fn view_metrics(size: egui::Vec2, pixels_per_point: f32, zoom: f32) -> ([u32; 2], f32) {
    let zoom = if zoom.is_finite() { zoom.clamp(ZOOM_MIN, ZOOM_MAX) } else { 1.0 };
    (
        [(size.x / zoom).round() as u32, (size.y / zoom).round() as u32],
        pixels_per_point * zoom,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_keeps_the_pixel_count() {
        // 倍率 1 のままなら、今までどおり
        assert_eq!(view_metrics(egui::vec2(1106.0, 756.0), 2.0, 1.0), ([1106, 756], 2.0));
        // 0.5 なら、倍の広さのページを、半分の倍率で描かせる（ピクセル数は同じ）
        assert_eq!(view_metrics(egui::vec2(1106.0, 756.0), 2.0, 0.5), ([2212, 1512], 1.0));
        // 範囲の外や壊れた値は、範囲に収める
        assert_eq!(view_metrics(egui::vec2(100.0, 100.0), 1.0, 0.1).0, [200, 200]);
        assert_eq!(view_metrics(egui::vec2(100.0, 100.0), 1.0, f32::NAN), ([100, 100], 1.0));
    }

    #[test]
    fn only_page_moves_are_sent_to_the_plugin() {
        assert_eq!(plugin_action_name(MangaAction::NextPage), Some("next_page"));
        assert_eq!(plugin_action_name(MangaAction::OnePrevPage), Some("one_prev_page"));
        assert_eq!(plugin_action_name(MangaAction::FullScreen), None);
        assert_eq!(plugin_action_name(MangaAction::ZoomIn), None);
    }
}
