# Static review evidence; run from the project root. ReferenceRoot holds the
# unpacked, published crates (directory names below), not a Rust installation.
param([Parameter(Mandatory)][string]$ReferenceRoot)
$ErrorActionPreference = 'Stop'
$files = @(Get-Item src-tauri/Cargo.toml, src-tauri/build.rs) + @(Get-ChildItem src-tauri/src -Recurse -Filter *.rs | Sort-Object FullName)
$dir = New-Item -ItemType Directory -Force .verification
$report = Join-Path $dir 'rust-source.txt'
$listing = foreach ($file in $files) {
    $path = [IO.Path]::GetRelativePath($pwd.Path, $file.FullName)
    $lines = @(Get-Content -LiteralPath $file.FullName)
    "=== $path ($($lines.Count) lines) ==="
    for ($i = 0; $i -lt $lines.Count; $i++) { '{0,4}: {1}' -f ($i + 1), $lines[$i] }
}
$listing | Set-Content -Encoding utf8 $report
$listing | Where-Object { $_.StartsWith('===') }

# Keep the actual upstream declarations next to the line-numbered local code.
$refs = [ordered]@{
    'tauri-2.12.7/Cargo.toml' = '^(unstable|tray-icon|image-ico|image-png) ='
    'tauri-2.12.7/src/lib.rs' = 'LogicalPosition,|config::\{Config, WebviewUrl|webview::\{Webview,|window::\{Monitor, Window|fn (get_window|get_webview|manage|state|path|app_handle)\b'
    'tauri-2.12.7/src/app.rs' = 'pub enum WindowEvent|^  (Resized\(|ScaleFactorChanged \{|CloseRequested \{)|pub fn (prevent_close|setup|exit|invoke_handler|handle|run)\b'
    'tauri-2.12.7/src/window/mod.rs' = 'pub fn (new<L:|add_child|inner_size|min_inner_size|visible|title|build|on_window_event|scale_factor|webviews|show|hide|unminimize|set_focus|is_visible|is_minimized)\b|pub fn new<L:'
    'tauri-2.12.7/src/webview/mod.rs' = 'pub fn new<L:|pub fn (data_directory|label|window|set_position|set_size|hide|show|reload)\b|CommandArg.*for Webview'
    'tauri-2.12.7/src/ipc/channel.rs' = 'pub fn send\(|CommandArg.*for Channel'
    'tauri-2.12.7/src/ipc/authority.rs' = 'cmd\.(windows|webviews).*matches\((window|webview)'
    'tauri-2.12.7/src/image/mod.rs' = 'pub fn from_bytes'
    'tauri-2.12.7/src/tray/mod.rs' = 'pub enum (MouseButton|TrayIconEvent)|pub fn (with_id|icon|tooltip|menu|show_menu_on_left_click|on_tray_icon_event|on_menu_event|app_handle|build)\b'
    'tauri-2.12.7/src/menu/builders/menu.rs' = 'pub fn (new|build|text|separator)\b'
    'tauri-2.12.7/src/menu/mod.rs' = 'pub struct MenuEvent|pub fn id\(&self\) -> &MenuId'
    'tauri-2.12.7/src/path/desktop.rs' = 'pub fn app_(config|local_data)_dir'
    'tauri-build-2.7.6/src/acl.rs' = 'pub struct AppManifest|pub fn commands'
    'tauri-build-2.7.6/src/lib.rs' = 'pub fn try_build|pub fn app_manifest\(mut self, manifest: AppManifest'
    'tauri-plugin-single-instance-2.5.5/src/lib.rs' = 'pub fn init<R'
    'tauri-plugin-window-state-2.5.0/src/lib.rs' = 'pub struct StateFlags|const (SIZE|POSITION)|fn save_window_state|pub fn (with_state_flags|build)\b|on_window_ready\('
}
foreach ($entry in $refs.GetEnumerator()) {
    $matchesInSource = @(Select-String -Path (Join-Path $ReferenceRoot $entry.Key) -Pattern $entry.Value -Context 0,4)
    if (!$matchesInSource.Count) { throw "Missing source reference: $($entry.Key)" }
    "=== $($entry.Key) ===" | Add-Content $report
    foreach ($m in $matchesInSource) { @("$($m.LineNumber): $($m.Line)") + $m.Context.PostContext | Add-Content $report }
}
"Upstream API excerpts: $($refs.Count) source files -> .verification/rust-source.txt"

function Captures($path, $pattern) {
    [regex]::Matches((Get-Content $path -Raw), $pattern) | ForEach-Object { $_.Groups[1].Value } | Sort-Object -Unique
}
$commands = @(Captures 'src-tauri/src/commands.rs' '#\[tauri::command\]\s+pub fn (\w+)')
$sets = @{
    handler = @(Captures 'src-tauri/src/lib.rs' 'commands::(\w+)')
    manifest = @(Captures 'src-tauri/build.rs' '"(\w+)"')
    frontend = @(Captures 'src/sidebar/main.ts' 'invokeAction\("(\w+)"')
    capability = @((Get-Content src-tauri/capabilities/local-ui.json -Raw | ConvertFrom-Json).permissions |
        ForEach-Object { $_ -replace '^allow-', '' -replace '-', '_' } | Sort-Object)
}
if (!$commands.Count) { throw 'No IPC commands found' }
foreach ($set in $sets.GetEnumerator()) {
    if (Compare-Object $commands $set.Value) { throw "IPC list mismatch: $($set.Key)" }
}
"IPC declarations = handler = manifest = capability = frontend: $($commands -join ', ')"
