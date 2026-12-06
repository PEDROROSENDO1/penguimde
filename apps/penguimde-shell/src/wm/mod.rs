use compact_str::CompactString;
use iced::Subscription;
use iced::futures::SinkExt;
use iced::futures::channel::mpsc as futures_mpsc;
use penguimde_core::spawn_detached;
use serde::Deserialize;
use std::process::{Command, Stdio};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader as TokioBufReader};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WindowInfo {
    pub id: CompactString,
    pub title: String,
    pub app_id: CompactString,
    pub workspace: usize,
    pub focused: bool,
    pub minimized: bool,
    pub maximized: bool,
    pub fullscreen: bool,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OutputBounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Default for OutputBounds {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceInfo {
    pub index: usize,
    pub active: bool,
    pub windows: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WmSnapshot {
    pub workspaces: Vec<WorkspaceInfo>,
    pub windows: Vec<WindowInfo>,
    pub focused_window: Option<WindowInfo>,
    pub output: OutputBounds,
}

impl Default for WmSnapshot {
    fn default() -> Self {
        Self {
            workspaces: (1..=4)
                .map(|i| WorkspaceInfo {
                    index: i,
                    active: i == 1,
                    windows: 0,
                })
                .collect(),
            windows: Vec::new(),
            focused_window: None,
            output: OutputBounds::default(),
        }
    }
}

#[derive(Deserialize)]
struct WorkspacesPayload {
    #[serde(default)]
    workspaces: Vec<RawWorkspace>,
}

#[derive(Deserialize)]
struct RawWorkspace {
    index: usize,
    #[serde(default)]
    active: bool,
    #[serde(default)]
    windows: usize,
}

#[derive(Deserialize)]
struct WindowsPayload {
    #[serde(default)]
    windows: Vec<RawWindow>,
}

#[derive(Deserialize)]
struct RawWindow {
    id: CompactString,
    #[serde(default)]
    title: String,
    #[serde(default)]
    app_id: CompactString,
    #[serde(default = "default_ws")]
    workspace: usize,
    #[serde(default)]
    focused: bool,
    #[serde(default)]
    minimized: bool,
    #[serde(default)]
    maximized: bool,
    #[serde(default)]
    fullscreen: bool,
    #[serde(default)]
    x: i32,
    #[serde(default)]
    y: i32,
    #[serde(default)]
    width: i32,
    #[serde(default)]
    height: i32,
}

#[derive(Deserialize)]
struct OutputsPayload {
    #[serde(default)]
    outputs: Vec<RawOutput>,
}

#[derive(Deserialize)]
struct RawOutput {
    #[serde(default)]
    focused: bool,
    #[serde(default)]
    x: i32,
    #[serde(default)]
    y: i32,
    #[serde(default)]
    width: i32,
    #[serde(default)]
    height: i32,
}

fn default_ws() -> usize {
    1
}

pub fn query_snapshot() -> WmSnapshot {
    let (workspaces, (windows, output)) = std::thread::scope(|s| {
        let h_ws = s.spawn(query_workspaces);
        let h_out = s.spawn(query_focused_output);
        let wins = query_windows();
        let ws = h_ws
            .join()
            .unwrap_or_else(|_| WmSnapshot::default().workspaces);
        let out = h_out.join().unwrap_or_default();
        (ws, (wins, out))
    });
    let focused_window = windows.iter().find(|w| w.focused).cloned();
    WmSnapshot {
        workspaces,
        windows,
        focused_window,
        output,
    }
}

pub fn parse_workspaces_json(bytes: &[u8]) -> Vec<WorkspaceInfo> {
    let Ok(payload) = serde_json::from_slice::<WorkspacesPayload>(bytes) else {
        return WmSnapshot::default().workspaces;
    };
    if payload.workspaces.is_empty() {
        return WmSnapshot::default().workspaces;
    }
    payload
        .workspaces
        .into_iter()
        .map(|w| WorkspaceInfo {
            index: w.index,
            active: w.active,
            windows: w.windows,
        })
        .collect()
}

pub fn parse_windows_json(bytes: &[u8]) -> Vec<WindowInfo> {
    let Ok(payload) = serde_json::from_slice::<WindowsPayload>(bytes) else {
        return Vec::new();
    };
    payload
        .windows
        .into_iter()
        .map(|w| WindowInfo {
            id: w.id,
            title: w.title,
            app_id: w.app_id,
            workspace: w.workspace,
            focused: w.focused,
            minimized: w.minimized,
            maximized: w.maximized,
            fullscreen: w.fullscreen,
            x: w.x,
            y: w.y,
            width: w.width,
            height: w.height,
        })
        .collect()
}

pub fn parse_outputs_json(bytes: &[u8]) -> OutputBounds {
    let Ok(payload) = serde_json::from_slice::<OutputsPayload>(bytes) else {
        return OutputBounds::default();
    };
    let chosen = payload
        .outputs
        .iter()
        .find(|o| o.focused)
        .or_else(|| payload.outputs.first());
    match chosen {
        Some(o) if o.width > 0 && o.height > 0 => OutputBounds {
            x: o.x,
            y: o.y,
            width: o.width,
            height: o.height,
        },
        _ => OutputBounds::default(),
    }
}

fn query_focused_output() -> OutputBounds {
    let Ok(out) = Command::new("pila")
        .args(["msg", "--json", "outputs"])
        .output()
    else {
        return OutputBounds::default();
    };
    parse_outputs_json(&out.stdout)
}

fn query_workspaces() -> Vec<WorkspaceInfo> {
    let Ok(out) = Command::new("pila")
        .args(["msg", "--json", "workspaces"])
        .output()
    else {
        return WmSnapshot::default().workspaces;
    };
    parse_workspaces_json(&out.stdout)
}

fn query_windows() -> Vec<WindowInfo> {
    let Ok(out) = Command::new("pila")
        .args(["msg", "--json", "windows"])
        .output()
    else {
        return Vec::new();
    };
    parse_windows_json(&out.stdout)
}

async fn query_workspaces_async() -> Vec<WorkspaceInfo> {
    let Ok(out) = tokio::process::Command::new("pila")
        .args(["msg", "--json", "workspaces"])
        .output()
        .await
    else {
        return WmSnapshot::default().workspaces;
    };
    parse_workspaces_json(&out.stdout)
}

async fn query_windows_async() -> Vec<WindowInfo> {
    let Ok(out) = tokio::process::Command::new("pila")
        .args(["msg", "--json", "windows"])
        .output()
        .await
    else {
        return Vec::new();
    };
    parse_windows_json(&out.stdout)
}

async fn query_focused_output_async() -> OutputBounds {
    let Ok(out) = tokio::process::Command::new("pila")
        .args(["msg", "--json", "outputs"])
        .output()
        .await
    else {
        return OutputBounds::default();
    };
    parse_outputs_json(&out.stdout)
}

async fn query_snapshot_async() -> WmSnapshot {
    let (workspaces, windows, output) = tokio::join!(
        query_workspaces_async(),
        query_windows_async(),
        query_focused_output_async()
    );
    let focused_window = windows.iter().find(|w| w.focused).cloned();
    WmSnapshot {
        workspaces,
        windows,
        focused_window,
        output,
    }
}

/// Event-driven async subscription to `pila msg --json subscribe` (0% CPU when idle).
pub fn subscribe_pila() -> Subscription<WmSnapshot> {
    Subscription::run(|| {
        iced::stream::channel(
            16,
            |mut output: futures_mpsc::Sender<WmSnapshot>| async move {
                let mut last_snap = query_snapshot_async().await;
                if output.send(last_snap.clone()).await.is_err() {
                    return;
                }
                let mut line = String::with_capacity(256);
                loop {
                    if let Ok(mut child) = tokio::process::Command::new("pila")
                        .args(["msg", "--json", "subscribe"])
                        .stdout(Stdio::piped())
                        .stderr(Stdio::null())
                        .spawn()
                    {
                        if let Some(stdout) = child.stdout.take() {
                            let mut reader = TokioBufReader::new(stdout);
                            loop {
                                line.clear();
                                match reader.read_line(&mut line).await {
                                    Ok(0) | Err(_) => break,
                                    Ok(_) if !line.trim().is_empty() => {
                                        // Coalesce rapid bursts
                                        tokio::time::sleep(Duration::from_millis(16)).await;
                                        let snap = query_snapshot_async().await;
                                        if snap != last_snap {
                                            last_snap = snap.clone();
                                            if output.send(snap).await.is_err() {
                                                let _ = child.kill().await;
                                                return;
                                            }
                                        }
                                    }
                                    Ok(_) => {}
                                }
                            }
                        }
                        let _ = child.wait().await;
                    }
                    tokio::time::sleep(Duration::from_millis(1000)).await;
                }
            },
        )
    })
}

pub fn switch_workspace(index: usize) {
    run_action(&format!("workspace {index}"));
}

pub fn focus_window(id: &str) {
    spawn_detached("pila", &["msg", "focus", id]);
}

pub fn close_window(id: &str) {
    spawn_detached("pila", &["msg", "close", id]);
}

pub fn minimize_window(id: &str) {
    spawn_detached("pila", &["msg", "minimize", id]);
}

pub fn move_window_to_workspace(id: &str, workspace: usize) {
    apply_workspace_moves(vec![(id.to_string(), workspace)], None);
}

/// Executes a batch of `(window_id, target_workspace)` moves sequentially on a single
/// worker thread to avoid `focus` + `move-to-workspace` races across windows, then
/// optionally restores the active workspace.
pub fn apply_workspace_moves(moves: Vec<(String, usize)>, restore_workspace: Option<usize>) {
    if moves.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        for (id, workspace) in moves {
            let _ = Command::new("pila")
                .args(["msg", "focus", &id])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
            let _ = Command::new("pila")
                .args(["msg", "action", "move-to-workspace", &workspace.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        if let Some(ws) = restore_workspace {
            let _ = Command::new("pila")
                .args(["msg", "action", "workspace", &ws.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    });
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicWorkspacePlan {
    pub workspaces: Vec<WorkspaceInfo>,
    pub compact_moves: Vec<(CompactString, usize)>,
    pub occupied: Vec<usize>,
    pub compacted: bool,
}

/// Maps a workspace index onto dense compacted workspace indices (`1..=occupied.len() + 1`).
#[inline]
pub fn remap_workspace_index(ws: usize, occupied: &[usize]) -> usize {
    if occupied.is_empty() {
        return 1;
    }
    match occupied.iter().position(|&occ| occ >= ws) {
        Some(pos) => pos + 1,
        None => occupied.len() + 1,
    }
}

/// Computes GNOME-style dynamic workspaces:
/// - Compacts any empty middle workspaces by shifting higher occupied workspaces down (`3 -> 2`, etc.).
/// - Always guarantees exactly one trailing empty workspace (or `[1]` when zero windows exist).
pub fn plan_dynamic_workspaces(
    windows: &[WindowInfo],
    active_ws: usize,
    allow_compact_active_empty: bool,
) -> DynamicWorkspacePlan {
    let mut occupied: Vec<usize> = windows
        .iter()
        .filter_map(|w| (w.workspace >= 1).then_some(w.workspace))
        .collect();
    occupied.sort_unstable();
    occupied.dedup();

    let deferred_active_empty = !allow_compact_active_empty
        && active_ws >= 1
        && !occupied.contains(&active_ws)
        && occupied.iter().any(|&ws| ws > active_ws);

    if deferred_active_empty {
        let max_ws = occupied.last().copied().unwrap_or(1).max(active_ws);
        let workspaces = (1..=max_ws + 1)
            .map(|idx| WorkspaceInfo {
                index: idx,
                active: idx == active_ws,
                windows: windows.iter().filter(|w| w.workspace == idx).count(),
            })
            .collect();
        return DynamicWorkspacePlan {
            workspaces,
            compact_moves: Vec::new(),
            occupied,
            compacted: false,
        };
    }

    let mut compact_moves = Vec::new();
    for w in windows {
        if w.workspace >= 1
            && let Some(pos) = occupied.iter().position(|&occ| occ == w.workspace)
        {
            let target = pos + 1;
            if target != w.workspace {
                compact_moves.push((w.id.clone(), target));
            }
        }
    }

    let total_ws = (occupied.len() + 1).max(1);
    let mapped_active = remap_workspace_index(active_ws.max(1), &occupied).clamp(1, total_ws);

    let workspaces = (1..=total_ws)
        .map(|idx| {
            let win_count = if idx <= occupied.len() {
                let orig = occupied[idx - 1];
                windows.iter().filter(|w| w.workspace == orig).count()
            } else {
                0
            };
            WorkspaceInfo {
                index: idx,
                active: idx == mapped_active,
                windows: win_count,
            }
        })
        .collect();

    DynamicWorkspacePlan {
        workspaces,
        compact_moves,
        occupied,
        compacted: true,
    }
}

pub fn run_action(action: &str) {
    let mut args = vec!["msg", "action"];
    args.extend(action.split_whitespace());
    spawn_detached("pila", &args);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn win(id: &str, ws: usize) -> WindowInfo {
        WindowInfo {
            id: CompactString::from(id),
            workspace: ws,
            ..Default::default()
        }
    }

    #[test]
    fn dynamic_workspaces_always_keep_single_trailing_empty() {
        let p0 = plan_dynamic_workspaces(&[], 1, true);
        assert_eq!(p0.workspaces.len(), 1);
        assert_eq!(p0.workspaces[0].index, 1);
        assert!(p0.workspaces[0].active);

        let p1 = plan_dynamic_workspaces(&[win("a", 1)], 1, true);
        assert_eq!(
            p1.workspaces
                .iter()
                .map(|w| (w.index, w.windows))
                .collect::<Vec<_>>(),
            vec![(1, 1), (2, 0)]
        );

        let p4 = plan_dynamic_workspaces(
            &[win("a", 1), win("b", 2), win("c", 3), win("d", 4)],
            4,
            true,
        );
        assert_eq!(
            p4.workspaces
                .iter()
                .map(|w| (w.index, w.windows))
                .collect::<Vec<_>>(),
            vec![(1, 1), (2, 1), (3, 1), (4, 1), (5, 0)]
        );
    }

    #[test]
    fn dynamic_workspaces_compact_middle_empty_and_shift_down() {
        let windows = vec![win("a", 1), win("c", 3), win("d", 4)];
        let plan = plan_dynamic_workspaces(&windows, 3, true);
        assert_eq!(
            plan.compact_moves,
            vec![(CompactString::from("c"), 2), (CompactString::from("d"), 3),]
        );
        assert_eq!(
            plan.workspaces
                .iter()
                .map(|w| (w.index, w.windows, w.active))
                .collect::<Vec<_>>(),
            vec![(1, 1, false), (2, 1, true), (3, 1, false), (4, 0, false)]
        );
    }
}
