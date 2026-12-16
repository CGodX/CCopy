#![windows_subsystem = "windows"]

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use global_hotkey::{GlobalHotKeyEvent, HotKeyState};
use slint::{ComponentHandle, Model, SharedString, Timer, TimerMode, VecModel};

#[cfg(target_os = "windows")]
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS};
#[cfg(target_os = "windows")]
use windows_sys::Win32::System::Threading::CreateMutexW;

use crate::clipboard_item::ClipboardItem;
use crate::filter::{
    append_model, compute_card_height, ensure_thumbnail_job, fill_model, thumbnail_path, ThumbJob,
    LIST_SPACING,
};
use crate::hotkey::HotkeyRegistrar;
use crate::platform::PasteTarget;
use crate::storage::Storage;
use crate::updater::{CheckResult, UpdateInfo};

mod autostart;
mod categories;
mod clipboard_history;
mod clipboard_item;
mod common;
mod drag;
mod filter;
mod hotkey;
mod i18n;
mod platform;
mod settings;
mod storage;
mod sync;
mod tray;
mod ui;
mod updater;

pub use ui::*;

/// 设置项键名
pub const SETTING_HOTKEY: &str = "hotkey";
pub const SETTING_LANGUAGE: &str = "language";
pub const SETTING_MAX_HISTORY: &str = "max_history";
pub const SETTING_MAX_AGE_DAYS: &str = "max_age_days";

/// 同步相关设置项键名
pub const SETTING_SYNC_ENABLED: &str = "sync_enabled";
pub const SETTING_SYNC_URL: &str = "sync_url";
pub const SETTING_SYNC_USERNAME: &str = "sync_username";
pub const SETTING_SYNC_PASSWORD: &str = "sync_password";
pub const SETTING_SYNC_IMAGE_ENABLED: &str = "sync_image_enabled";
pub const SETTING_SYNC_MARKED_ONLY: &str = "sync_marked_only";
pub const SETTING_SYNC_RETAIN_MONTHS: &str = "sync_retain_months";

/// 单实例检测：通过命名互斥体保证程序只能运行一个实例
/// 返回 true 表示这是唯一实例，可以继续运行；返回 false 表示已有实例在运行
#[cfg(target_os = "windows")]
fn ensure_single_instance() -> bool {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;

    // 互斥体名称使用应用标识，保证全局唯一
    let name: Vec<u16> = OsStr::new("CCopy_SingleInstance_Mutex")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        // binitialowner 传 0（FALSE），不主动占有互斥体
        let handle = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if handle.is_null() {
            // 创建失败，放行让程序继续运行（避免完全无法启动）
            return true;
        }
        // GetLastError 检查是否已存在同名互斥体
        let err = windows_sys::Win32::Foundation::GetLastError();
        if err == ERROR_ALREADY_EXISTS as u32 {
            CloseHandle(handle);
            return false;
        }
        // 互斥体句柄保持不关闭，进程退出时系统自动回收
        // 使用静态变量持有句柄，防止被优化回收
        static MUTEX_HANDLE: std::sync::atomic::AtomicPtr<std::ffi::c_void> =
            std::sync::atomic::AtomicPtr::new(std::ptr::null_mut());
        MUTEX_HANDLE.store(handle, std::sync::atomic::Ordering::SeqCst);
    }
    true
}

#[cfg(not(target_os = "windows"))]
fn ensure_single_instance() -> bool {
    true
}

fn main() {
    // 单实例限制：已有实例在运行则直接退出
    if !ensure_single_instance() {
        return;
    }

    let app = MainWindow::new().unwrap();

    let storage = Rc::new(RefCell::new(Storage::open().unwrap()));

    // 初始化国际化语言（默认 auto 跟随系统，未命中回退 English）
    {
        let saved_lang = storage.borrow().get_setting(SETTING_LANGUAGE).ok().flatten();
        let pref = i18n::LanguagePreference::parse(saved_lang.as_deref());
        i18n::init(pref);
        i18n::apply_to_main_window(&app);
    }

    let history_model = Rc::new(VecModel::default());
    app.set_history(history_model.clone().into());

    // 填充分类元数据，驱动 UI 按钮渲染与键盘循环（保留 Rc 引用以支持切换语言即时刷新）
    let cat_model = Rc::new(VecModel::from(
        categories::CATEGORIES
            .iter()
            .map(|c| CategoryDef {
                id: c.id.into(),
                label: c.label().into(),
            })
            .collect::<Vec<_>>(),
    ));
    app.set_categories(cat_model.clone().into());

    // 当前最大历史数（0=不限制），从设置加载，运行时可变更
    let max_history = Rc::new(Cell::new(settings::load_max_history_value(&storage)));
    // 当前最大保留天数（0=不限制），从设置加载，运行时可变更
    let max_age_days = Rc::new(Cell::new(settings::load_max_age_value(&storage)));

    // 分页加载状态：列表与清理规则解耦，列表展示按页加载
    const PAGE_SIZE: usize = 50;
    let loaded_count = Rc::new(Cell::new(0usize));
    let has_more = Rc::new(Cell::new(true));
    let loading = Rc::new(Cell::new(false));
    let current_query = Rc::new(RefCell::new(String::new()));
    let current_category = Rc::new(RefCell::new(categories::DEFAULT_CATEGORY.to_string()));

    // 重载历史（重置分页，查第一页）：用于打开面板、切换分类、搜索、删除等场景
    let selected_category = Rc::new(RefCell::new(categories::DEFAULT_CATEGORY.to_string()));
    let selected_id = Rc::new(Cell::new(0));

    // Slint 渲染后回传的卡片真实排版高度表（id -> height_px），彻底消除长列表滚动的累积 Y 坐标漂移
    let actual_heights: Rc<RefCell<std::collections::HashMap<i32, f32>>> =
        Rc::new(RefCell::new(std::collections::HashMap::new()));
    let heights_dirty = Rc::new(Cell::new(false));
    {
        let actual_heights = actual_heights.clone();
        let heights_dirty = heights_dirty.clone();
        app.on_sync_card_height(move |id, height_px| {
            if id <= 0 || height_px < 38.0 {
                return;
            }
            let mut map = actual_heights.borrow_mut();
            let changed = map
                .get(&id)
                .map(|old| (*old - height_px).abs() > 0.25)
                .unwrap_or(true);
            if changed {
                map.insert(id, height_px);
                heights_dirty.set(true);
            }
        });
    }

    fn resolve_card_height(
        actual_heights: &RefCell<std::collections::HashMap<i32, f32>>,
        row: &ui::HistoryItem,
    ) -> f32 {
        if row.has_thumbnail {
            return crate::filter::IMAGE_CARD_HEIGHT;
        }
        actual_heights
            .borrow()
            .get(&row.id)
            .copied()
            .unwrap_or(row.card_height)
            .max(38.0)
    }

    // 异步缩略图加载：后台线程只做磁盘 IO（ensure_thumbnail_job），就绪后回传 id，
    // 解码成 slint::Image 必须在主线程（slint::Image 非 Send）。
    // 支持 urgent（当前可视区优先插队）与 normal（后台分页预生成）双优先级队列。
    #[derive(Default)]
    struct ThumbWorkQueue {
        urgent: std::collections::VecDeque<(u64, ThumbJob)>,
        normal: std::collections::VecDeque<(u64, ThumbJob)>,
    }
    let thumb_generation = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let (thumb_tx, thumb_rx) = mpsc::channel::<(u64, i32)>();
    let thumb_queue = Arc::new((
        Mutex::new(ThumbWorkQueue::default()),
        std::sync::Condvar::new(),
    ));
    {
        let generation = thumb_generation.clone();
        let queue_pair = thumb_queue.clone();
        std::thread::spawn(move || {
            let data_dir = crate::storage::data_dir();
            let (lock, cvar) = &*queue_pair;
            loop {
                let next_job = {
                    let mut q = lock.lock().unwrap();
                    loop {
                        let cur_batch = generation.load(std::sync::atomic::Ordering::SeqCst);
                        while q.urgent.front().map(|(b, _)| *b != cur_batch).unwrap_or(false) {
                            q.urgent.pop_front();
                        }
                        while q.normal.front().map(|(b, _)| *b != cur_batch).unwrap_or(false) {
                            q.normal.pop_front();
                        }
                        if let Some(item) = q.urgent.pop_front().or_else(|| q.normal.pop_front()) {
                            break item;
                        }
                        q = cvar.wait(q).unwrap();
                    }
                };
                let (batch, job) = next_job;
                if generation.load(std::sync::atomic::Ordering::SeqCst) != batch {
                    continue;
                }
                let ok = ensure_thumbnail_job(&data_dir, &job);
                if !ok || generation.load(std::sync::atomic::Ordering::SeqCst) != batch {
                    continue;
                }
                if thumb_tx.send((batch, job.id)).is_err() {
                    return;
                }
            }
        });
    }
    let thumb_rx = Rc::new(RefCell::new(thumb_rx));
    let history_model_for_thumb = history_model.clone();
    let app_weak_for_thumb = app.as_weak();
    let thumb_queue_for_timer = thumb_queue.clone();
    let actual_heights_for_thumb = actual_heights.clone();
    let heights_dirty_for_thumb = heights_dirty.clone();
    let thumb_timer = Timer::default();
    {
        let thumb_rx = thumb_rx.clone();
        let history_model_for_thumb = history_model_for_thumb.clone();
        let app_weak_for_thumb = app_weak_for_thumb.clone();
        let generation = thumb_generation.clone();
        let last_view = Cell::new(None);
        // 记录当前批次已派发过紧急补全的缩略图 id，防止源文件缺失时每 50ms 重复入队
        let requested_repairs: RefCell<(u64, std::collections::HashSet<i32>)> =
            RefCell::new((0, std::collections::HashSet::new()));
        thumb_timer.start(TimerMode::Repeated, std::time::Duration::from_millis(50), move || {
            let batch = generation.load(std::sync::atomic::Ordering::SeqCst);
            let mut ready_ids = std::collections::HashSet::new();
            while let Ok((ready_batch, ready_id)) = thumb_rx.borrow().try_recv() {
                if ready_batch == batch {
                    ready_ids.insert(ready_id);
                }
            }
            let dirty_heights = heights_dirty_for_thumb.replace(false);
            let Some(app) = app_weak_for_thumb.upgrade() else { return };
            let model = app.get_history();
            let visible = app.window().is_visible();
            let top = (-app.get_viewport_y()).max(0.0);
            let height = app.get_visible_height().max(320.0);
            let view = (top.to_bits(), height.to_bits(), model.row_count(), batch, visible);
            if ready_ids.is_empty() && !dirty_heights && last_view.get() == Some(view) {
                return;
            }
            last_view.set(Some(view));
            let data_dir = crate::storage::data_dir();
            let mut y = 0.0_f32;
            let mut urgent_jobs = Vec::new();
            // 双阈值迟滞（Hysteresis）：
            // - 进入可视区上下 1.5 屏（load_view）即提前加载纹理；
            // - 滚出可视区上下 2.5 屏之外（!keep_view）或隐藏面板后才释放纹理，彻底杜绝边界微滚闪烁。
            for idx in 0..model.row_count() {
                let Some(mut row) = model.row_data(idx) else { continue };
                let row_height = resolve_card_height(&actual_heights_for_thumb, &row);
                let item_top = y;
                let item_bottom = y + row_height;
                y += row_height + LIST_SPACING;
                if !row.has_thumbnail { continue; }
                let load_view =
                    visible && item_bottom >= top - height * 1.5 && item_top <= top + height * 2.5;
                let keep_view =
                    visible && item_bottom >= top - height * 2.5 && item_top <= top + height * 3.5;
                if !keep_view {
                    if row.thumbnail.size().width > 0 {
                        row.thumbnail = slint::Image::default();
                        history_model_for_thumb.set_row_data(idx, row);
                    }
                } else if load_view && (row.thumbnail.size().width == 0 || ready_ids.contains(&row.id)) {
                    if let Some(path) = thumbnail_path(&data_dir, row.blob_path.as_str()) {
                        if path.exists() {
                            if let Ok(img) = slint::Image::load_from_path(&path) {
                                row.thumbnail = img;
                                history_model_for_thumb.set_row_data(idx, row);
                            }
                        } else if !row.blob_path.is_empty() {
                            let mut rep = requested_repairs.borrow_mut();
                            if rep.0 != batch {
                                rep.0 = batch;
                                rep.1.clear();
                            }
                            if rep.1.insert(row.id) {
                                let src_opt = (!row.thumb_source_path.is_empty())
                                    .then(|| row.thumb_source_path.to_string());
                                if src_opt.is_some() || !row.blob_path.starts_with("blobs/file_thumbs/") {
                                    urgent_jobs.push(ThumbJob {
                                        id: row.id,
                                        cache_key: row.blob_path.to_string(),
                                        source_path: src_opt,
                                    });
                                }
                            }
                        }
                    }
                }
            }
            if !urgent_jobs.is_empty() {
                let (lock, cvar) = &*thumb_queue_for_timer;
                if let Ok(mut q) = lock.lock() {
                    for job in urgent_jobs {
                        q.urgent.push_back((batch, job));
                    }
                    cvar.notify_one();
                }
            }
        });
    }
    std::mem::forget(thumb_timer);

    let load_thumbnails_fn: Rc<dyn Fn(Vec<ThumbJob>, bool)> = Rc::new({
        let generation = thumb_generation.clone();
        let queue_pair = thumb_queue.clone();
        move |pending: Vec<ThumbJob>, reset: bool| {
            // 重载时永久淘汰旧批次；翻页追加沿用当前批次，避免丢失前页任务。
            let batch = if reset {
                generation.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1
            } else {
                generation.load(std::sync::atomic::Ordering::SeqCst)
            };
            let (lock, cvar) = &*queue_pair;
            if let Ok(mut q) = lock.lock() {
                if reset {
                    q.urgent.clear();
                    q.normal.clear();
                }
                for job in pending {
                    q.normal.push_back((batch, job));
                }
                if !q.normal.is_empty() {
                    cvar.notify_one();
                }
            }
        }
    });

    // 首次加载第一页
    {
        if let Ok(items) = storage.borrow().query_items("", categories::DEFAULT_CATEGORY, PAGE_SIZE, 0) {
            let pending = fill_model(&history_model, &items);
            loaded_count.set(items.len());
            has_more.set(items.len() == PAGE_SIZE);
            load_thumbnails_fn.clone()(pending, true);
        }
    }

// 同步协调器：配置可用时构建，apply_sync_config 后重建
// 用 Rc<RefCell<Option<...>>> 包裹：None 表示同步未启用
let sync_coordinator: Rc<RefCell<Option<sync::SharedCoordinator>>> =
    Rc::new(RefCell::new(sync::build_coordinator(sync::config::SyncConfig::load(&storage))));

let clipboard_self_guard = crate::clipboard_history::ClipboardSelfGuard::new();
let paste_target = Rc::new(Cell::new(None));
// 面板最近一次显示时间，用于失焦自动隐藏的延迟判断
let last_shown = Rc::new(Cell::new(None::<Instant>));

app.set_edit_note_id(-1);

fn reset_selected_id(app: &MainWindow, selected_id: &Cell<i32>, _storage: &Storage) {
    let first = app.get_history().iter().next().map(|i| i.id).unwrap_or(0);
    selected_id.set(first);
    app.set_selected_id(first);
}

reset_selected_id(&app, &selected_id, &storage.borrow());

// 重载历史（支持「重置回第一页」与「保留当前已加载页数及滚动位置」两种模式）
let reload_history_with_mode: Rc<dyn Fn(bool)> = Rc::new({
    let storage = storage.clone();
    let history_model = history_model.clone();
    let loaded_count = loaded_count.clone();
    let has_more = has_more.clone();
    let current_query = current_query.clone();
    let current_category = current_category.clone();
    let selected_id = selected_id.clone();
    let load_thumbs = load_thumbnails_fn.clone();
    let actual_heights_for_reload = actual_heights.clone();
    let app_weak = app.as_weak();
    move |preserve_view: bool| {
        let query = current_query.borrow().clone();
        let category = current_category.borrow().clone();
        let app_opt = app_weak.upgrade();
        let keep_pages = preserve_view
            && app_opt
                .as_ref()
                .map(|a| a.window().is_visible())
                .unwrap_or(false);
        let target_limit = if keep_pages {
            loaded_count.get().max(PAGE_SIZE)
        } else {
            PAGE_SIZE
        };
        if let Ok(items) = storage
            .borrow()
            .query_items(&query, &category, target_limit, 0)
        {
            if !keep_pages && actual_heights_for_reload.borrow().len() > 2048 {
                actual_heights_for_reload.borrow_mut().clear();
            }
            let pending = fill_model(&history_model, &items);
            loaded_count.set(items.len());
            has_more.set(items.len() >= target_limit);
            if let Some(app) = app_opt {
                if !keep_pages {
                    app.set_viewport_y(0.0);
                } else {
                    // 若后台删除/清理使总内容高度缩短，裁剪 viewport_y 防止悬在列表底部之外
                    let count = history_model.row_count();
                    let mut total_h: f32 = 0.0;
                    for i in 0..count {
                        if let Some(r) = history_model.row_data(i) {
                            total_h += resolve_card_height(&actual_heights_for_reload, &r);
                        }
                    }
                    if count > 1 {
                        total_h += ((count - 1) as f32) * LIST_SPACING;
                    }
                    let vis_h = app.get_visible_height().max(0.0);
                    let max_scroll = (total_h - vis_h).max(0.0);
                    let cur_vp = app.get_viewport_y();
                    let clamped_vp = cur_vp.clamp(-max_scroll, 0.0);
                    if (clamped_vp - cur_vp).abs() > 0.5 {
                        app.set_viewport_y(clamped_vp);
                    }
                    // 若当前选中的记录仍在列表中则保持选中，否则回退首条
                    let cur_sel = selected_id.get();
                    if cur_sel <= 0 || !items.iter().any(|i| i.id == Some(cur_sel as i64)) {
                        let first = items.first().and_then(|i| i.id).unwrap_or(0) as i32;
                        selected_id.set(first);
                        app.set_selected_id(first);
                    }
                }
                load_thumbs(pending, true);
            }
        }
    }
});

// 重置回第一页的重载包装（用于打开面板、切换分类、搜索、粘贴后重置等）
let reload_history: Rc<dyn Fn()> = Rc::new({
    let reload_mode = reload_history_with_mode.clone();
    move || reload_mode(false)
});

// 后台更新触发的平滑重载（面板可见时保留已滚动加载的页数与滚动条位置）
let reload_history_preserve: Rc<dyn Fn()> = Rc::new({
    let reload_mode = reload_history_with_mode.clone();
    move || reload_mode(true)
});

let drag_state = Rc::new(RefCell::new(None::<drag::DragState>));
let app_weak = app.as_weak();
let drag_state_clone = drag_state.clone();
app.on_drag_started(move || {
    if let Some(app) = app_weak.upgrade() {
        if let Some((cursor_x, cursor_y)) = drag::cursor_position() {
            let window_position = app.window().position();
            *drag_state_clone.borrow_mut() = Some(drag::DragState {
                window_x: window_position.x,
                window_y: window_position.y,
                cursor_x,
                cursor_y,
            });
        }
    }
});

let app_weak = app.as_weak();
let drag_state_weak = drag_state.clone();
app.on_dragged(move || {
    if let Some(state) = *drag_state_weak.borrow() {
        if let Some((cursor_x, cursor_y)) = drag::cursor_position() {
            let dx = cursor_x - state.cursor_x;
            let dy = cursor_y - state.cursor_y;
            if let Some(app) = app_weak.upgrade() {
                app.window().set_position(slint::PhysicalPosition::new(
                    state.window_x + dx,
                    state.window_y + dy,
                ));
            }
        }
    }
});

    let selected_id_for_open = selected_id.clone();
    let selected_category_for_open = selected_category.clone();
    let reload_for_open = reload_history.clone();
    let current_query_for_open = current_query.clone();
    let current_category_for_open = current_category.clone();
    let last_shown_for_open = last_shown.clone();
    let storage_for_open = storage.clone();
    let max_history_for_open = max_history.clone();
    let max_age_for_open = max_age_days.clone();
    let app_weak = app.as_weak();
    app.on_panel_opened(move || {
        // 面板打开时按规则清理一次，覆盖「不复制但会看面板」的场景
        let _ = storage_for_open
            .borrow()
            .purge_by_rule(max_history_for_open.get(), max_age_for_open.get());
        // 重置搜索和分类，重新加载第一页
        *current_query_for_open.borrow_mut() = String::new();
        *current_category_for_open.borrow_mut() = categories::DEFAULT_CATEGORY.to_string();
        *selected_category_for_open.borrow_mut() = categories::DEFAULT_CATEGORY.to_string();
        reload_for_open();
        last_shown_for_open.set(Some(Instant::now()));
        if let Some(app) = app_weak.upgrade() {
            app.set_search_text(String::new().into());
            app.set_selected_category(categories::DEFAULT_CATEGORY.into());
            app.set_edit_note_id(-1);
            app.set_viewport_y(0.0);
            reset_selected_id(&app, &selected_id_for_open, &storage_for_open.borrow());
            // 延迟触发 focus，等窗口完成系统激活后再设置输入焦点
            let app_weak = app.as_weak();
            slint::Timer::single_shot(std::time::Duration::from_millis(50), move || {
                if let Some(app) = app_weak.upgrade() {
                    app.invoke_focus_search();
                }
            });
        }
    });

let selected_id_for_search = selected_id.clone();
let current_query_for_search = current_query.clone();
let current_category_for_search = current_category.clone();
let selected_category_for_search = selected_category.clone();
let storage_for_search = storage.clone();
let reload_for_search = reload_history.clone();
let app_weak = app.as_weak();
app.on_search_changed(move |query| {
    *current_query_for_search.borrow_mut() = query.to_string();
    *current_category_for_search.borrow_mut() = selected_category_for_search.borrow().clone();
    reload_for_search();
    if let Some(app) = app_weak.upgrade() {
        app.set_viewport_y(0.0);
        reset_selected_id(&app, &selected_id_for_search, &storage_for_search.borrow());
    }
});

    // 应用分类切换：写 selected/current category，按当前 query 重载列表，重置选中项
    let apply_category: Rc<dyn Fn(&str)> = Rc::new({
        let selected_category = selected_category.clone();
        let current_category = current_category.clone();
        let current_query = current_query.clone();
        let reload_history = reload_history.clone();
        let selected_id = selected_id.clone();
        let storage_for_category = storage.clone();
        let app_weak = app.as_weak();
        move |category: &str| {
            *selected_category.borrow_mut() = category.to_string();
            *current_category.borrow_mut() = category.to_string();
            let q = if let Some(app) = app_weak.upgrade() {
                app.get_search_text().to_string()
            } else {
                current_query.borrow().clone()
            };
            *current_query.borrow_mut() = q;
            reload_history();
            if let Some(app) = app_weak.upgrade() {
                app.set_selected_category(category.into());
                app.set_viewport_y(0.0);
                reset_selected_id(&app, &selected_id, &storage_for_category.borrow());
            }
        }
    });

    let apply_category_for_changed = apply_category.clone();
    app.on_category_changed(move |category| {
        apply_category_for_changed(category.as_str());
    });

    // 键盘 Alt+←/→ 循环分类：Rust 算出下一个，复用 apply_category 落地
    let apply_category_for_cycle = apply_category.clone();
    let app_weak_for_cycle = app.as_weak();
    app.on_cycle_category(move |direction| {
        let cur = app_weak_for_cycle
            .upgrade()
            .map(|a| a.get_selected_category().to_string())
            .unwrap_or_else(|| categories::DEFAULT_CATEGORY.to_string());
        let next = categories::cycle(&cur, direction);
        apply_category_for_cycle(next);
    });

    let history_model_for_move = history_model.clone();
    let selected_id_for_move = selected_id.clone();
    let actual_heights_for_move = actual_heights.clone();
    let app_weak = app.as_weak();
    app.on_move_selection(move |delta| {
        // 从已加载的 model 读取可见项做键盘导航
        let visible: Vec<i32> = history_model_for_move
            .iter()
            .map(|i| i.id)
            .collect();
        if visible.is_empty() {
            return;
        }
        let pos = visible
            .iter()
            .position(|id| *id == selected_id_for_move.get())
            .unwrap_or(0);
        let next = (pos as i32 + delta).clamp(0, visible.len() as i32 - 1) as usize;
        let id = visible[next];
        selected_id_for_move.set(id);
        if let Some(app) = app_weak.upgrade() {
            app.set_selected_id(id);
            // 滚动确保选中项可见：优先使用 Slint 回传的精确排版高度，零长列表误差
            let item_h = history_model_for_move
                .row_data(next)
                .map(|r| resolve_card_height(&actual_heights_for_move, &r))
                .unwrap_or(38.0);
            let mut item_top = 0.0;
            for i in 0..next {
                let h = history_model_for_move
                    .row_data(i)
                    .map(|r| resolve_card_height(&actual_heights_for_move, &r))
                    .unwrap_or(38.0);
                item_top += h + LIST_SPACING;
            }
            let item_bottom = item_top + item_h;
            let visible_h = app.get_visible_height() as f32;
            let mut vp = app.get_viewport_y() as f32;
            if item_top < -vp {
                vp = -item_top;
            } else if item_bottom > -vp + visible_h {
                vp = -(item_bottom - visible_h);
            }
            let max_vp = app.get_content_height() as f32 - visible_h;
            let vp = vp.min(0.0).max(-max_vp.max(0.0));
            app.set_viewport_y(vp);
        }
    });

    let app_weak = app.as_weak();
    let selected_category_for_confirm = selected_category.clone();
    let selected_id_for_confirm = selected_id.clone();
    let guard_for_confirm = clipboard_self_guard.clone();
    let storage_for_confirm = storage.clone();
    let paste_target_for_confirm = paste_target.clone();
    let reload_for_confirm = reload_history.clone();
    let current_query_for_confirm = current_query.clone();
    let current_category_for_confirm = current_category.clone();
    app.on_confirm_selection(move || {
        // 按 id 从库查单条，不再依赖内存 visible 列表
        let item = match storage_for_confirm
            .borrow()
            .get_item(selected_id_for_confirm.get() as i64)
        {
            Ok(Some(item)) => item,
            _ => return,
        };

        if matches!(restore_clipboard_item(&item, &guard_for_confirm), Ok(true)) {
            if let Some(id) = item.id {
                let _ = storage_for_confirm
                    .borrow_mut()
                    .mark_used(id, crate::common::now_millis());
            }
            // 重置搜索和分类，重新加载第一页
            *current_query_for_confirm.borrow_mut() = String::new();
            *current_category_for_confirm.borrow_mut() = categories::DEFAULT_CATEGORY.to_string();
            *selected_category_for_confirm.borrow_mut() = categories::DEFAULT_CATEGORY.to_string();
            reload_for_confirm();
            if let Some(app) = app_weak.upgrade() {
                app.set_search_text(String::new().into());
                app.set_selected_category(categories::DEFAULT_CATEGORY.into());
                reset_selected_id(&app, &selected_id_for_confirm, &storage_for_confirm.borrow());
                let _ = app.hide();
            }
            if let Some(target) = paste_target_for_confirm.get() {
                crate::platform::paste_to_target(PasteTarget::Foreground(target));
            } else if let Some(target) = crate::platform::foreground_window() {
                crate::platform::paste_to_target(PasteTarget::Foreground(target));
            }
        }
    });

    let app_weak = app.as_weak();
    let history_model_for_note = history_model.clone();
    let storage_for_note = storage.clone();
    let sync_for_note = sync_coordinator.clone();
    app.on_edit_note_confirm(move |id, note_text| {
        let trimmed = note_text.trim();
        let note = if trimmed.is_empty() {
            None
        } else {
            Some(note_text.to_string())
        };
        let prev_note = storage_for_note
            .borrow()
            .get_item(id as i64)
            .ok()
            .flatten()
            .and_then(|i| i.note);
        if prev_note == note {
            if let Some(app) = app_weak.upgrade() {
                app.set_edit_note_id(-1);
                app.invoke_focus_search();
            }
            return;
        }
        let had_previous_note = prev_note
            .as_deref()
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if storage_for_note
            .borrow_mut()
            .update_note(id as i64, note.clone())
            .is_ok()
        {
            // 只更新 model 中对应行的 note 显示，不重置分页
            let target_id = id;
            let display_note = note.as_deref().unwrap_or("");
            for idx in 0..history_model_for_note.row_count() {
                let row = history_model_for_note.row_data(idx).unwrap();
                if row.id == target_id {
                    let mut new_row = row;
                    new_row.note = SharedString::from(display_note);
                    new_row.card_height = compute_card_height(
                        new_row.text.as_str(),
                        note.as_deref(),
                        new_row.has_thumbnail,
                        !new_row.tag_text.is_empty(),
                    );
                    history_model_for_note.set_row_data(idx, new_row);
                    break;
                }
            }
            // 同步推送：备注变更（含清空原有备注）生成全量快照事件
            if let Some(item) = storage_for_note.borrow().get_item(id as i64).ok().flatten() {
                if let Some(coord) = sync_for_note.borrow().as_ref() {
                    coord.lock().unwrap().push_note_change(&item, had_previous_note);
                }
            }
        }
        if let Some(app) = app_weak.upgrade() {
            app.set_edit_note_id(-1);
            app.invoke_focus_search();
        }
    });

    let app_weak = app.as_weak();
    app.on_edit_note_cancel(move || {
        if let Some(app) = app_weak.upgrade() {
            app.set_edit_note_id(-1);
            app.invoke_focus_search();
        }
    });

    // F2 编辑选中项备注：根据 selected_id 查找对应 index
    let history_model_for_edit = history_model.clone();
    let selected_id_for_edit = selected_id.clone();
    let app_weak = app.as_weak();
    app.on_edit_selected_note(move || {
        let target_id = selected_id_for_edit.get();
        for idx in 0..history_model_for_edit.row_count() {
            let row = history_model_for_edit.row_data(idx).unwrap();
            if row.id == target_id {
                if let Some(app) = app_weak.upgrade() {
                    app.set_edit_note_id(target_id);
                    app.set_edit_note_text(row.note);
                    app.set_edit_note_row_index(idx as i32);
                }
                break;
            }
        }
    });

    let app_weak = app.as_weak();
    app.on_hide_requested(move || {
        if let Some(app) = app_weak.upgrade() {
            let _ = app.hide();
        }
    });

    let app_weak = app.as_weak();
    let selected_category_for_select = selected_category.clone();
    let selected_id_for_select = selected_id.clone();
    let guard_for_select = clipboard_self_guard.clone();
    let storage_for_select = storage.clone();
    let paste_target_for_select = paste_target.clone();
    let reload_for_select = reload_history.clone();
    let current_query_for_select = current_query.clone();
    let current_category_for_select = current_category.clone();
    app.on_item_selected(move |id| {
        // 按 id 从库查单条
        let item = match storage_for_select.borrow().get_item(id as i64) {
            Ok(Some(item)) => item,
            _ => return,
        };
        selected_id_for_select.set(id);

        if matches!(restore_clipboard_item(&item, &guard_for_select), Ok(true)) {
            if let Some(item_id) = item.id {
                let _ = storage_for_select
                    .borrow_mut()
                    .mark_used(item_id, crate::common::now_millis());
            }
            // 重置搜索和分类，重新加载第一页
            *current_query_for_select.borrow_mut() = String::new();
            *current_category_for_select.borrow_mut() = categories::DEFAULT_CATEGORY.to_string();
            *selected_category_for_select.borrow_mut() = categories::DEFAULT_CATEGORY.to_string();
            reload_for_select();
            if let Some(app) = app_weak.upgrade() {
                app.set_search_text(String::new().into());
                app.set_selected_category(categories::DEFAULT_CATEGORY.into());
                reset_selected_id(&app, &selected_id_for_select, &storage_for_select.borrow());
                let _ = app.hide();
            }
            if let Some(target) = paste_target_for_select.get() {
                crate::platform::paste_to_target(PasteTarget::Foreground(target));
            } else if let Some(target) = crate::platform::foreground_window() {
                crate::platform::paste_to_target(PasteTarget::Foreground(target));
            }
        }
    });

    let history_model_for_delete = history_model.clone();
    let storage_for_delete = storage.clone();
    let loaded_count_for_delete = loaded_count.clone();
    let selected_id_for_delete = selected_id.clone();
    let sync_for_delete = sync_coordinator.clone();
    let app_weak = app.as_weak();
    app.on_item_deleted(move |id| {
        // 删前查 hash，用于同步推送 delete 事件
        let hash_opt = storage_for_delete
            .borrow()
            .get_item(id as i64)
            .ok()
            .flatten()
            .map(|i| i.hash);
        let _ = storage_for_delete.borrow_mut().delete_item(id as i64);
        // 从 model 移除对应行，不重置分页；若删除的是当前选中项则顺延选中相邻项
        let mut removed_idx = None;
        for idx in 0..history_model_for_delete.row_count() {
            if history_model_for_delete.row_data(idx).unwrap().id == id {
                history_model_for_delete.remove(idx);
                removed_idx = Some(idx);
                let cur = loaded_count_for_delete.get();
                if cur > 0 {
                    loaded_count_for_delete.set(cur - 1);
                }
                break;
            }
        }
        if selected_id_for_delete.get() == id {
            let remaining = history_model_for_delete.row_count();
            let next_id = if remaining == 0 {
                0
            } else {
                let next_idx = removed_idx.unwrap_or(0).min(remaining - 1);
                history_model_for_delete
                    .row_data(next_idx)
                    .map(|r| r.id)
                    .unwrap_or(0)
            };
            selected_id_for_delete.set(next_id);
            if let Some(app) = app_weak.upgrade() {
                app.set_selected_id(next_id);
            }
        }
        // 同步推送 delete 事件
        if let Some(hash) = hash_opt {
            if let Some(coord) = sync_for_delete.borrow().as_ref() {
                coord.lock().unwrap().push_delete(&hash);
            }
        }
    });

    let (tx, rx) = mpsc::channel();
    crate::clipboard_history::start_clipboard_watcher(tx, clipboard_self_guard.clone());
    let storage_for_cb = storage.clone();
    let max_history_for_cb = max_history.clone();
    let max_age_for_cb = max_age_days.clone();
    let reload_for_cb = reload_history_preserve.clone();
    let sync_for_cb = sync_coordinator.clone();
    let rx = std::rc::Rc::new(std::cell::RefCell::new(rx));
    let watcher_timer = slint::Timer::default();
    watcher_timer.start(
        slint::TimerMode::Repeated,
        std::time::Duration::from_millis(100),
        move || {
            let rx = rx.borrow();
            let mut batch_items = Vec::new();
            while let Ok(item) = rx.try_recv() {
                batch_items.push(item);
            }
            if batch_items.is_empty() {
                return;
            }
            // 批量写入 + 一次清理在同一个 borrow 内完成，之后释放再单次刷新 UI
            let mut any_upserted = false;
            {
                let storage = storage_for_cb.borrow_mut();
                for item in &batch_items {
                    if storage.upsert_item(item).is_ok() {
                        any_upserted = true;
                    }
                }
                if any_upserted {
                    let _ = storage.purge_by_rule(max_history_for_cb.get(), max_age_for_cb.get());
                }
            }
            if any_upserted {
                reload_for_cb();
                if let Some(coord) = sync_for_cb.borrow().as_ref() {
                    if let Ok(c) = coord.lock() {
                        for item in &batch_items {
                            c.push_upsert(item);
                        }
                    }
                }
            }
        },
    );
    std::mem::forget(watcher_timer);

    // 滚动到底部加载更多：按当前 query/category 查下一页，追加到 model
    let storage_for_more = storage.clone();
    let history_model_for_more = history_model.clone();
    let loaded_count_for_more = loaded_count.clone();
    let has_more_for_more = has_more.clone();
    let loading_for_more = loading.clone();
    let current_query_for_more = current_query.clone();
    let current_category_for_more = current_category.clone();
    let load_thumbs_for_more = load_thumbnails_fn.clone();
    app.on_load_more(move || {
        // 无更多数据或正在加载时跳过，防重复
        if !has_more_for_more.get() || loading_for_more.get() {
            return;
        }
        loading_for_more.set(true);
        let query = current_query_for_more.borrow().clone();
        let category = current_category_for_more.borrow().clone();
        let offset = loaded_count_for_more.get();
        if let Ok(items) = storage_for_more
            .borrow()
            .query_items(&query, &category, PAGE_SIZE, offset)
        {
            let pending = append_model(&history_model_for_more, &items);
            let new_count = offset + items.len();
            loaded_count_for_more.set(new_count);
            has_more_for_more.set(items.len() == PAGE_SIZE);
            // 仅追加页的缩略图进后台队列，不影响已加载项
            load_thumbs_for_more(pending, false);
        }
        loading_for_more.set(false);
    });

    let app_weak = app.as_weak();
    app.window().on_close_requested(move || {
        if let Some(app) = app_weak.upgrade() {
            let _ = app.hide();
        }
        slint::CloseRequestResponse::HideWindow
    });

    // 热键注册器：从设置加载快捷键规格，支持运行时替换
    let mut registrar = match HotkeyRegistrar::new() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("创建热键管理器失败: {e}");
            app.run().unwrap();
            return;
        }
    };
    let spec = settings::load_hotkey_spec(&storage);
    let current_hotkey_id = Rc::new(Cell::new(registrar.register(&spec)));
    let registrar = Rc::new(RefCell::new(registrar));

    // 设置窗口强引用（保持存活），关闭时置 None
    let settings_window_ref: Rc<RefCell<Option<SettingsWindow>>> =
        Rc::new(RefCell::new(None));

    // 共享的更新检查结果：启动自动检查与设置页手动检查共用（跨线程，用 Arc+Mutex）
    let update_info: Arc<Mutex<Option<UpdateInfo>>> = Arc::new(Mutex::new(None));

    // 托盘句柄占位：创建托盘后写入，供切换语言时即时刷新菜单文案
    let tray_handle: Rc<RefCell<Option<tray::TrayHandle>>> = Rc::new(RefCell::new(None));

    // 打开设置的统一逻辑：主窗口按钮和托盘菜单共用
    let open_settings_fn: Rc<dyn Fn()> = Rc::new({
        let storage = storage.clone();
        let registrar = registrar.clone();
        let hotkey_id = current_hotkey_id.clone();
        let settings_ref = settings_window_ref.clone();
        let selected_id = selected_id.clone();
        let max_history = max_history.clone();
        let max_age_days = max_age_days.clone();
        let reload_history = reload_history.clone();
        let update_info = update_info.clone();
        let sync_coord = sync_coordinator.clone();
        let cat_model = cat_model.clone();
        let tray_handle = tray_handle.clone();
        let app_weak = app.as_weak();
        move || {
            let app = app_weak.clone();
            let storage = storage.clone();
            let registrar = registrar.clone();
            let hotkey_id = hotkey_id.clone();
            let settings_ref = settings_ref.clone();
            let selected_id = selected_id.clone();
            let max_history = max_history.clone();
            let max_age_days = max_age_days.clone();
            let reload_history = reload_history.clone();
            let update_info = update_info.clone();
            let sync_coord = sync_coord.clone();
            let storage_for_refresh = storage.clone();
            let reload_for_lang = reload_history.clone();
            let app_for_lang = app.clone();
            let cat_model_for_lang = cat_model.clone();
            let tray_for_lang = tray_handle.clone();
            let refresh = move || {
                max_history.set(settings::load_max_history_value(&storage_for_refresh));
                max_age_days.set(settings::load_max_age_value(&storage_for_refresh));
                // 清理规则变更后重新加载第一页
                reload_history();
                if let Some(app) = app.upgrade() {
                    reset_selected_id(&app, &selected_id, &storage_for_refresh.borrow());
                }
            };
            let on_language_changed = move || {
                if let Some(app) = app_for_lang.upgrade() {
                    i18n::apply_to_main_window(&app);
                }
                for (idx, c) in categories::CATEGORIES.iter().enumerate() {
                    cat_model_for_lang.set_row_data(
                        idx,
                        CategoryDef {
                            id: c.id.into(),
                            label: c.label().into(),
                        },
                    );
                }
                reload_for_lang();
                if let Some(tray) = tray_for_lang.borrow().as_ref() {
                    tray.refresh_labels();
                }
            };
            settings::open(
                storage,
                registrar,
                hotkey_id,
                settings_ref,
                refresh,
                on_language_changed,
                update_info,
                sync_coord,
            );
        }
    });

    // 主窗口设置按钮
    let open_for_btn = open_settings_fn.clone();
    app.on_open_settings(move || open_for_btn());

    // 固钉切换：状态已由 UI 双向绑定，此处无需额外处理
    app.on_pin_toggled(|| {});

    // 监听全局热键事件
    let app_weak = app.as_weak();
    let paste_target_for_hotkey = paste_target.clone();
    let hotkey_id_for_timer = current_hotkey_id.clone();
    let last_shown_for_timer = last_shown.clone();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, std::time::Duration::from_millis(50), move || {
        let Some(expected_id) = hotkey_id_for_timer.get() else {
            return;
        };
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.id == expected_id && event.state == HotKeyState::Pressed {
                if let Some(app) = app_weak.upgrade() {
                    crate::platform::open_panel_for_target(&app, &paste_target_for_hotkey);
                }
            }
        }
        // 窗口失去焦点自动隐藏（显示超过 250ms 且应用不在前台）
        // 固钉模式下窗口保持显示，不自动隐藏
        if let Some(app) = app_weak.upgrade() {
            if !app.get_pinned()
                && app.window().is_visible()
                && last_shown_for_timer.get().is_some_and(|t| t.elapsed() > std::time::Duration::from_millis(250))
                && !crate::platform::is_app_foreground(&app)
            {
                let _ = app.hide();
                last_shown_for_timer.set(None);
            }
        }
    });

    let open_for_tray = open_settings_fn.clone();
    *tray_handle.borrow_mut() =
        tray::create_tray_icon(app.as_weak(), paste_target.clone(), Box::new(move || open_for_tray()));

    // 启动后后台静默检查更新（延迟 3 秒，避免启动卡顿），结果存入共享状态供设置页读取
    {
        let update_info = update_info.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            if let Ok(CheckResult::Available(info)) = updater::check() {
                *update_info.lock().unwrap() = Some(info);
            }
        });
    }

    // 同步推送定时器：每 10 秒 flush 一次待推送队列
    // 合并短时间内的多次复制/删除，减少 WebDAV 请求
    {
        let sync_for_push = sync_coordinator.clone();
        let push_timer = Timer::default();
        push_timer.start(
            TimerMode::Repeated,
            std::time::Duration::from_secs(30),
            move || {
                let coord = match sync_for_push.borrow().as_ref() {
                    Some(c) => c.clone(),
                    None => return,
                };
                sync::spawn_flush_silent(coord);
            },
        );
        std::mem::forget(push_timer);
    }

    // 同步定时拉取：默认 60 秒触发，后台下载合并，主线程下次 tick 落库
    // 用 Arc<Mutex<Option<Result>>> 在后台线程和主线程间传递，避免 Rc 跨线程
    {
        let sync_for_pull = sync_coordinator.clone();
        let storage_for_pull = storage.clone();
        let reload_for_pull = reload_history_preserve.clone();
        // 待应用事件缓冲：后台线程写入，主线程消费
        let pending_events: Arc<Mutex<Option<Result<Vec<sync::event::SyncEvent>, String>>>> =
            Arc::new(Mutex::new(None));
        // 拉取节流：上次拉取未完成则跳过
        let pulling = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let pull_timer = Timer::default();
        pull_timer.start(
            TimerMode::Repeated,
            std::time::Duration::from_secs(sync::PULL_INTERVAL_SECS),
            move || {
                // 先消费上次拉取结果（主线程落库）
                let events_opt = pending_events.lock().unwrap().take();
                if let Some(result) = events_opt {
                    pulling.store(false, std::sync::atomic::Ordering::SeqCst);
                    if let Ok(events) = result {
                        if !events.is_empty() {
                            let applied = {
                                let storage = storage_for_pull.borrow();
                                if let Some(coord) = sync_for_pull.borrow().as_ref() {
                                    let c = coord.lock().unwrap();
                                    c.apply_events(&storage, events)
                                } else {
                                    sync::PullStats::default()
                                }
                            };
                            if applied.applied > 0 || applied.deleted > 0 {
                                reload_for_pull();
                            }
                        }
                    }
                }
                // 发起下一次拉取（后台线程，结果写入 pending_events）
                if pulling.swap(true, std::sync::atomic::Ordering::SeqCst) {
                    return; // 上次还在拉
                }
                let coord = match sync_for_pull.borrow().as_ref() {
                    Some(c) => c.clone(),
                    None => {
                        pulling.store(false, std::sync::atomic::Ordering::SeqCst);
                        return;
                    }
                };
                let buf = pending_events.clone();
                sync::spawn_pull(coord, move |result| {
                    *buf.lock().unwrap() = Some(result);
                });
            },
        );
        std::mem::forget(pull_timer);
    }

    // 启动后延迟清理一次过期同步归档
    {
        let coord = sync_coordinator.borrow().as_ref().cloned();
        if let Some(c) = coord {
            sync::spawn_cleanup(c);
        }
    }

    let _keep_alive = (registrar, timer);
    slint::run_event_loop_until_quit().unwrap();
}

/// 将选中记录写回系统剪贴板。返回 Ok(true) 表示确实向剪贴板写入了数据；
/// Ok(false) 表示条目缺少可写内容（不激活防回环守卫、也不触发粘贴）。
fn restore_clipboard_item(
    item: &ClipboardItem,
    self_guard: &crate::clipboard_history::ClipboardSelfGuard,
) -> clipboard_rs::Result<bool> {
    use clipboard_rs::{Clipboard, ClipboardContent, ClipboardContext};
    let clipboard = ClipboardContext::new()?;

    let mut expected_hashes = vec![item.hash.clone()];
    let mut contents: Vec<ClipboardContent> = Vec::new();

    match item.kind {
        crate::clipboard_item::ClipboardKind::Text => {
            if let Some(ref text) = item.text_content.as_ref().or(item.plain_text.as_ref()) {
                expected_hashes.push(crate::common::hash_content("text", text));
                contents.push(ClipboardContent::Text((*text).clone()));
            }
        }
        crate::clipboard_item::ClipboardKind::Html => {
            if let Some(ref html) = item.text_content {
                expected_hashes.push(crate::common::hash_content("html", html));
                contents.push(ClipboardContent::Html(html.clone()));
            }
            if let Some(ref text) = item.plain_text {
                expected_hashes.push(crate::common::hash_content("text", text));
                contents.push(ClipboardContent::Text(text.clone()));
            }
        }
        crate::clipboard_item::ClipboardKind::Rtf => {
            if let Some(ref rtf) = item.text_content {
                expected_hashes.push(crate::common::hash_content("rtf", rtf));
                contents.push(ClipboardContent::Rtf(rtf.clone()));
            }
            if let Some(ref text) = item.plain_text {
                expected_hashes.push(crate::common::hash_content("text", text));
                contents.push(ClipboardContent::Text(text.clone()));
            }
        }
        crate::clipboard_item::ClipboardKind::Image => {
            if let Some(ref blob) = item.blob_path {
                let full_path = crate::storage::data_dir().join(blob);
                if let Ok(data) = std::fs::read(full_path) {
                    use clipboard_rs::common::{RustImage, RustImageData};
                    if let Ok(img) = RustImageData::from_bytes(&data) {
                        if let Some(fp) = crate::clipboard_history::image_rgb_fingerprint(&img) {
                            expected_hashes.push(fp);
                        }
                        contents.push(ClipboardContent::Image(img));
                    }
                }
            }
        }
        crate::clipboard_item::ClipboardKind::Files => {
            let files: Vec<String> = item.files.iter().map(|f| f.path.clone()).collect();
            if !files.is_empty() {
                expected_hashes.push(crate::common::hash_content("files", &files.join("\n")));
                contents.push(ClipboardContent::Files(files));
            }
        }
        _ => {}
    }

    if contents.is_empty() {
        return Ok(false);
    }

    self_guard.begin_write(expected_hashes);
    match clipboard.set(contents) {
        Ok(()) => {
            self_guard.finish_write();
            Ok(true)
        }
        Err(e) => {
            self_guard.cancel_write();
            Err(e)
        }
    }
}
