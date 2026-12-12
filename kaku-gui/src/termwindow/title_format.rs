use std::collections::BTreeMap;

use mux::pane::CachePolicy;
use mux::tab::{PositionedPane, Tab};
use mux::Mux;
use wezterm_term::Progress;

use super::InputBroadcastMode;

#[derive(PartialEq, Eq, Debug)]
pub(super) struct TitleFormatKey {
    config_generation: usize,
    title_cols: usize,
    hover_col: Option<usize>,
    fullscreen: bool,
    input_broadcast_mode: InputBroadcastMode,
    left_status: String,
    right_status: String,
    window_title: String,
    tabs: Vec<TitleFormatTab>,
    rendered_panes: Vec<TitleFormatPane>,
}

#[derive(PartialEq, Eq, Debug)]
struct TitleFormatTab {
    tab_id: usize,
    tab_index: usize,
    is_active: bool,
    is_last_active: bool,
    tab_title: String,
    has_unread_bell: bool,
    panes: Vec<TitleFormatPane>,
}

#[derive(PartialEq, Eq, Debug)]
struct TitleFormatPane {
    pane_id: usize,
    pane_index: usize,
    is_active: bool,
    is_zoomed: bool,
    has_unseen_output: bool,
    left: usize,
    top: usize,
    width: usize,
    height: usize,
    pixel_width: usize,
    pixel_height: usize,
    title: String,
    progress: Progress,
    cwd: Option<String>,
    tty_name: Option<String>,
    domain_name: String,
    user_vars: BTreeMap<String, String>,
    foreground_process_name: Option<String>,
    process_info: Option<TitleProcessInfo>,
}

#[derive(PartialEq, Eq, Debug)]
struct TitleProcessInfo {
    pid: u32,
    name: String,
    executable: String,
    argv: Vec<String>,
}

impl super::TermWindow {
    pub(super) fn capture_title_format_key(&self, window: &mux::window::Window) -> TitleFormatKey {
        let border = self.get_os_border();
        let tab_bar_height = self.tab_bar_pixel_height().unwrap_or(0.);
        let tab_bar_y = if self.config.tab_bar_at_bottom {
            ((self.dimensions.pixel_height as f32) - (tab_bar_height + border.bottom.get() as f32))
                .max(0.)
        } else {
            border.top.get() as f32
        };
        let hovering_in_tab_bar = match &self.current_mouse_event {
            Some(event) => {
                let mouse_y = event.coords.y as f32;
                mouse_y >= tab_bar_y && mouse_y < tab_bar_y + tab_bar_height
            }
            None => false,
        };
        let cell_width = self.render_metrics.cell_size.width.max(1) as usize;
        let active_idx = window.get_active_idx();
        let last_active = window.get_last_active_idx();
        let mut tabs = Vec::new();
        let mut rendered_panes = Vec::new();
        for (idx, tab) in window.iter().enumerate() {
            if idx == active_idx {
                rendered_panes = self
                    .get_pos_panes_for_tab(tab)
                    .iter()
                    .map(|pos| self.title_pane_snapshot(pos))
                    .collect();
            }
            tabs.push(self.title_tab_snapshot(
                idx,
                tab,
                idx == active_idx,
                last_active == Some(idx),
            ));
        }

        TitleFormatKey {
            config_generation: self.config.generation(),
            title_cols: self.dimensions.pixel_width / cell_width,
            hover_col: hovering_in_tab_bar.then_some(self.last_mouse_coords.0),
            fullscreen: self.layout_is_effective_fullscreen(),
            input_broadcast_mode: self.input_broadcast_mode,
            left_status: self.left_status.clone(),
            right_status: self.right_status.clone(),
            window_title: window.get_title().to_string(),
            tabs,
            rendered_panes,
        }
    }

    fn title_tab_snapshot(
        &self,
        idx: usize,
        tab: &Tab,
        is_active: bool,
        is_last_active: bool,
    ) -> TitleFormatTab {
        let visible = tab.iter_panes();
        let all = tab.iter_panes_ignoring_zoom();
        let pane_state = self.pane_state.borrow();
        let has_unread_bell = all.iter().any(|pos| {
            pane_state
                .get(&pos.pane.pane_id())
                .is_some_and(|state| state.has_unread_bell)
        });
        drop(pane_state);

        TitleFormatTab {
            tab_id: tab.tab_id().as_usize(),
            tab_index: idx,
            is_active,
            is_last_active,
            tab_title: tab.get_title(),
            has_unread_bell,
            panes: visible
                .iter()
                .map(|pos| self.title_pane_snapshot(pos))
                .collect(),
        }
    }

    fn title_pane_snapshot(&self, pos: &PositionedPane) -> TitleFormatPane {
        let pane = &pos.pane;
        let user_vars: BTreeMap<String, String> = pane.copy_user_vars().into_iter().collect();
        let foreground_process_name = pane.get_foreground_process_name(CachePolicy::AllowStale);
        let process_info = if user_vars.contains_key("WEZTERM_PROG") {
            None
        } else {
            pane.get_foreground_process_info(CachePolicy::AllowStale)
                .map(|info| TitleProcessInfo {
                    pid: info.pid,
                    name: info.name,
                    executable: info.executable.to_string_lossy().into_owned(),
                    argv: info.argv,
                })
        };
        let domain_name = Mux::get()
            .get_domain(pane.domain_id())
            .map(|domain| domain.domain_name().to_string())
            .unwrap_or_default();

        TitleFormatPane {
            pane_id: pane.pane_id().as_usize(),
            pane_index: pos.index,
            is_active: pos.is_active,
            is_zoomed: pos.is_zoomed,
            has_unseen_output: pane.has_unseen_output(),
            left: pos.left,
            top: pos.top,
            width: pos.width,
            height: pos.height,
            pixel_width: pos.pixel_width,
            pixel_height: pos.pixel_height,
            title: pane.get_title(),
            progress: pane.get_progress(),
            cwd: pane
                .get_current_working_dir(CachePolicy::AllowStale)
                .map(|url| url.as_str().to_string()),
            tty_name: pane.tty_name(),
            domain_name,
            user_vars,
            foreground_process_name,
            process_info,
        }
    }
}
