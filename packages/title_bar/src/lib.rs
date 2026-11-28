//! 标题栏**内容** —— 对应 Zed 的 `crates/title_bar`。
//!
//! Zed 的 `TitleBar` 渲染的是窗口框架（`crates/platform_title_bar`）**里面**那一行：
//! 左边的 `File/Edit/…` 菜单与项目名、分支，右边的协作者 / 连接状态 / 用户菜单。
//! 窗口框架（拖拽区、最小化/最大化/关闭）在 [`aa_ui_iced::TitleBar`]；本 crate 只
//! 产出「内容」，由 app 塞进框架的插槽里 —— 与上游两个 crate 的分工一致。
//!
//! **菜单名与条目照 zed**（`zed/src/zed/app_menus.rs` 的 9 个菜单 + 各菜单里我们
//! 能对上的条目）—— 第一个就是 app name 菜单（上游叫 "Zed"，我们叫 "AaTerm"，
//! 收起态 ☰ 点开的就是它），**不是 Mac 专属**。还没有对应功能的条目**照上游
//! 显示但置灰**（`None` 动作），缺口留在界面上看得见，而不是悄悄省略。
//!
//! **未搬**：
//!
//! - 菜单里剩下的条目（New File/Open/Save/Find/…），它们要命令系统、编辑器、
//!   终端面板这些还不存在的东西；
//! - 菜单开着时悬停别的菜单**就换过去**（上游 `open_menus_on_hover` 默认是关的，
//!   只有「已经有一个菜单开着」时才跟着指针换；那条设置本身要设置系统）、
//!   菜单栏可整体展开成一行（上游 `show_menus` 默认 false —— 收起成 ☰，点开
//!   第一个菜单；展开成整行的设置等 settings 系统建好再做）、
//!   菜单里的上下键选择与回车确认（要 `ContextMenu` 有选中态）；
//! - user menu 里登录态才有的部分（用户名、组织切换、Sign Out）—— 等有账号
//!   系统再说；Settings 等通用条目照上游显示但置灰（还没有对应的动作系统）；
//! - 右侧那一串（协作者头像、连接状态、更新版本、登录按钮）—— 等有账号与
//!   协作再说；
//! - 项目名的下拉是「最近项目」（zed `render_recent_projects_popover`），我们这里
//!   只是复制路径 / 在文件管理器里打开。

use std::path::{Path, PathBuf};
use std::rc::Rc;

use aa_theme_iced::Theme as AppTheme;
use aa_ui_iced::{ContextMenu, ContextMenuEntry};
use iced::widget::{container, mouse_area, row};
use iced::{Alignment, Element};

/// 项目名的显示上限 —— 上游 `title_bar::MAX_PROJECT_NAME_LENGTH`。
const MAX_PROJECT_NAME_LENGTH: usize = 40;
/// 分支名的显示上限 —— 上游 `title_bar::MAX_BRANCH_NAME_LENGTH`。
const MAX_BRANCH_NAME_LENGTH: usize = 40;

/// 菜单栏上的一个菜单。
///
/// 名字与顺序照 zed（`app_menus.rs`）：File / Edit / Selection / View / Go / Run /
/// Window / Help。Mac 上还会多出 `Zed` 与 `Editor Layout`，Linux 没有。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuKind {
    /// 应用名菜单（上游 Linux 也有：`app_menus.rs` 的 "Zed" 菜单，entries[0]，
    /// 收起态 ☰ 点开的就是它）。
    App,
    /// 文件
    File,
    /// 编辑
    Edit,
    /// 选择
    Selection,
    /// 视图
    View,
    /// 跳转
    Go,
    /// 运行
    Run,
    /// 窗口
    Window,
    /// 帮助
    Help,
}

impl MenuKind {
    /// 菜单栏上的全部菜单，按显示顺序。
    pub const ALL: [MenuKind; 9] = [
        MenuKind::App,
        MenuKind::File,
        MenuKind::Edit,
        MenuKind::Selection,
        MenuKind::View,
        MenuKind::Go,
        MenuKind::Run,
        MenuKind::Window,
        MenuKind::Help,
    ];

    /// 菜单上显示的名字。
    pub fn label(self) -> &'static str {
        match self {
            MenuKind::App => "AaTerm",
            MenuKind::File => "File",
            MenuKind::Edit => "Edit",
            MenuKind::Selection => "Selection",
            MenuKind::View => "View",
            MenuKind::Go => "Go",
            MenuKind::Run => "Run",
            MenuKind::Window => "Window",
            MenuKind::Help => "Help",
        }
    }

    /// 左右相邻的那个菜单（到两头绕回去）。
    ///
    /// 上游 `navigate_menus_in_direction`（`application_menu.rs`）：菜单开着时按
    /// 左右键在菜单之间换，从最后一个往右回到第一个。
    pub fn neighbour(self, step: i32) -> MenuKind {
        let index = Self::ALL
            .iter()
            .position(|kind| *kind == self)
            .expect("每个菜单都在 ALL 里");
        let count = Self::ALL.len() as i32;
        Self::ALL[(index as i32 + step).rem_euclid(count) as usize]
    }

    /// 菜单里的条目：`action` 为 `None` 就是置灰占位（上游有、我们还没有）。
    fn entries(self) -> &'static [MenuEntry] {
        match self {
            MenuKind::App => APP_MENU,
            MenuKind::File => FILE_MENU,
            MenuKind::Edit => EDIT_MENU,
            MenuKind::Selection => SELECTION_MENU,
            MenuKind::View => VIEW_MENU,
            MenuKind::Go => GO_MENU,
            MenuKind::Run => RUN_MENU,
            MenuKind::Window => WINDOW_MENU,
            MenuKind::Help => HELP_MENU,
        }
    }
}

/// 各菜单的条目表。
///
/// 写成 `const` 而不是在 `entries()` 里就地造：就地 `&[..]` 借的是临时数组，
/// 活不到 `'static`，而菜单表本来就该是编译期的常量。
/// 应用名菜单 —— 对应上游 `app_menus.rs` 的 "Zed" 菜单（Linux 也有，不是 Mac
/// 专属），条目按上游形状裁剪：About/Check for Updates/Settings 子菜单
/// （aa-term 的 `ContextMenu` 还没有子菜单，摊平成四条）/Extensions/Quit。
/// 还没有对应动作的置灰；Quit 走 `CloseWindow`（单窗口应用里就是退出）。
const APP_MENU: &[MenuEntry] = &[
    MenuEntry::disabled("About AaTerm"),
    MenuEntry::disabled("Check for Updates"),
    MenuEntry::separator(),
    MenuEntry::disabled("Open Settings"),
    MenuEntry::disabled("Open Keymap"),
    MenuEntry::disabled("Select Theme…"),
    MenuEntry::disabled("Select Icon Theme…"),
    MenuEntry::separator(),
    MenuEntry::disabled("Extensions"),
    MenuEntry::separator(),
    MenuEntry::new("Quit AaTerm", Some(MenuAction::CloseWindow)),
];

const FILE_MENU: &[MenuEntry] = &[
    MenuEntry::new("New Thread", Some(MenuAction::NewThread)),
    MenuEntry::separator(),
    MenuEntry::disabled("New Window"),
    MenuEntry::disabled("Open…"),
    MenuEntry::separator(),
    // 单窗口应用里 File > Quit 就是关掉窗口（同 `CloseWindow`）。
    MenuEntry::new("Quit", Some(MenuAction::CloseWindow)),
];

const EDIT_MENU: &[MenuEntry] = &[
    MenuEntry::new("Copy", Some(MenuAction::Copy)),
    MenuEntry::new("Paste", Some(MenuAction::Paste)),
    MenuEntry::separator(),
    MenuEntry::disabled("Select All"),
];

const SELECTION_MENU: &[MenuEntry] = &[
    MenuEntry::disabled("Select All"),
    MenuEntry::disabled("Expand Selection"),
    MenuEntry::disabled("Add Cursor Above"),
];

const VIEW_MENU: &[MenuEntry] = &[
    MenuEntry::new("Toggle Sidebar", Some(MenuAction::ToggleSidebar)),
    MenuEntry::separator(),
    MenuEntry::disabled("Zoom In"),
    MenuEntry::disabled("Zoom Out"),
    MenuEntry::disabled("Reset Zoom"),
];

const GO_MENU: &[MenuEntry] = &[
    MenuEntry::disabled("Go to Line…"),
    MenuEntry::disabled("Go to Symbol…"),
    MenuEntry::disabled("Next Problem"),
];

const RUN_MENU: &[MenuEntry] = &[
    MenuEntry::disabled("Run"),
    MenuEntry::disabled("Stop"),
    MenuEntry::separator(),
    MenuEntry::disabled("Run Without Debugging"),
];

const WINDOW_MENU: &[MenuEntry] = &[
    MenuEntry::new("Minimize", Some(MenuAction::Minimize)),
    MenuEntry::new("Maximize", Some(MenuAction::Maximize)),
    MenuEntry::separator(),
    MenuEntry::new("Close Window", Some(MenuAction::CloseWindow)),
];

const HELP_MENU: &[MenuEntry] = &[
    MenuEntry::disabled("Documentation"),
    MenuEntry::separator(),
    MenuEntry::disabled("About aa_term"),
];

/// 菜单里的一条。
struct MenuEntry {
    label: &'static str,
    action: Option<MenuAction>,
    separator: bool,
}

impl MenuEntry {
    const fn new(label: &'static str, action: Option<MenuAction>) -> Self {
        MenuEntry {
            label,
            action,
            separator: false,
        }
    }

    /// 置灰占位。
    const fn disabled(label: &'static str) -> Self {
        MenuEntry {
            label,
            action: None,
            separator: false,
        }
    }

    const fn separator() -> Self {
        MenuEntry {
            label: "",
            action: None,
            separator: true,
        }
    }
}

/// 菜单里点得到的动作。
///
/// 名字取的是**动作**（上游是 `#[derive(Action)]` 的结构体，如 `workspace::Copy`、
/// `zed_actions::Quit`），宿主再映射成自己的消息。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    /// File > New Thread
    NewThread,
    /// Edit > Copy（复制终端选区）
    Copy,
    /// Edit > Paste（粘贴进 shell）
    Paste,
    /// View > Toggle Sidebar
    ToggleSidebar,
    /// Window > Minimize
    Minimize,
    /// Window > Maximize
    Maximize,
    /// Window > Close Window / File > Quit。
    ///
    /// 上游两个是不同的动作（`CloseWindow` / `Quit`），我们单窗口：关掉最后一个窗口
    /// 就是退出，两条合一。
    CloseWindow,
    /// 项目名菜单：复制项目路径
    CopyProjectPath,
    /// 项目名菜单：在文件管理器里打开
    RevealProject,
    /// 分支菜单：复制分支名
    CopyBranchName,
}

/// 标题栏发出来的消息。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// 点了菜单栏上的某个菜单：请宿主在指针处弹菜单。
    ///
    /// 位置不用从这儿传：宿主自己跟踪指针（iced 拿不到控件的屏幕坐标）。
    ShowMenu(MenuKind),
    /// 指针移到了某个菜单按钮上 —— 已经有一个菜单开着时，宿主据此换菜单
    /// （上游 `application_menu.rs` 里那个 `on_hover`）。
    ///
    /// 收起态（默认）没有菜单按钮，这条目前没有产出方；留给将来展开成整行的
    /// 模式（上游 `show_menus = true`）。
    HoverMenu(MenuKind),
    /// 点了项目名：请宿主弹项目菜单。
    ShowProjectMenu,
    /// 点了分支名：请宿主弹分支菜单。
    ShowBranchMenu,
    /// 点了 user menu 按钮：请宿主弹用户菜单。
    ShowUserMenu,
    /// 点了 Sign In 按钮 —— aa-term 还没有账号系统，宿主只记日志占位；
    /// 按钮本体照上游未登录形态（可悬停、可点击）。
    SignIn,
    /// 点了侧边栏切换按钮 —— 与 View 菜单的 `Toggle Sidebar` 是同一个动作
    /// （宿主映射到 `MenuAction::ToggleSidebar`）。
    ToggleSidebar,
}

/// 标题栏内容的状态：菜单栏 + 项目名 + 分支。
#[derive(Debug, Default, Clone, PartialEq)]
pub struct TitleBar {
    project_path: Option<PathBuf>,
    project_name: Option<String>,
    branch: Option<String>,
}

impl TitleBar {
    /// 空的标题栏：没有项目（界面上就没项目名与分支）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 认下 `dir` 所在的项目：往上找仓库根、取项目名与当前分支。
    ///
    /// 不在仓库里时项目名取 `dir` 自己的名字、没有分支 —— 与 zed 打开一个普通
    /// 文件夹的情形一致。返回「有没有变化」，宿主可以据此决定要不要重画。
    pub fn set_project_at(&mut self, dir: &Path) -> bool {
        let (path, name, branch) = match worktree::find_root(dir) {
            Some(root) => {
                let name = worktree::project_name(&root);
                (root.clone(), name, worktree::branch(&root))
            }
            None => (dir.to_path_buf(), worktree::project_name(dir), None),
        };

        let changed = self.project_path.as_deref() != Some(path.as_path()) || self.branch != branch;
        self.project_path = Some(path);
        self.project_name = name;
        self.branch = branch;
        changed
    }

    /// 项目根目录（没设过就是 `None`）。
    pub fn project_path(&self) -> Option<&Path> {
        self.project_path.as_deref()
    }

    /// 项目名。
    pub fn project_name(&self) -> Option<&str> {
        self.project_name.as_deref()
    }

    /// 当前分支（detached 时是短 sha）。
    pub fn branch(&self) -> Option<&str> {
        self.branch.as_deref()
    }

    /// **画出来**的项目名（超长会截断）。
    ///
    /// 与 `view` 走同一份规则，测试要断言「画的是什么」时用它，别自己再截一遍。
    pub fn display_project_name(&self) -> Option<String> {
        self.project_name()
            .map(|name| truncate(name, MAX_PROJECT_NAME_LENGTH))
    }

    /// **画出来**的分支名（超长会截断）。
    pub fn display_branch(&self) -> Option<String> {
        self.branch()
            .map(|branch| truncate(branch, MAX_BRANCH_NAME_LENGTH))
    }
}

/// 某个菜单的下拉内容。
///
/// 位置由宿主给（指针位置）：iced 拿不到控件的屏幕坐标，所以菜单贴在指针处 ——
/// 上游是贴在菜单按钮下面。
pub fn menu<'a, Message: Clone + 'a>(
    kind: MenuKind,
    position: iced::Point,
    map: impl Fn(MenuAction) -> Message + 'a,
) -> ContextMenu<Message> {
    let map: Rc<dyn Fn(MenuAction) -> Message + 'a> = Rc::new(map);
    let mut menu = ContextMenu::new(position);
    for entry in kind.entries() {
        menu = if entry.separator {
            menu.separator()
        } else {
            let item = ContextMenuEntry::new(entry.label);
            menu.entry(match entry.action {
                Some(action) => {
                    let map = Rc::clone(&map);
                    item.on_press(map(action))
                }
                None => item.disabled(),
            })
        };
    }
    menu
}

/// 项目名按钮的下拉内容。
pub fn project_menu<'a, Message: Clone + 'a>(
    position: iced::Point,
    map: impl Fn(MenuAction) -> Message + 'a,
) -> ContextMenu<Message> {
    ContextMenu::new(position)
        .entry(
            ContextMenuEntry::new("Copy Project Path").on_press(map(MenuAction::CopyProjectPath)),
        )
        .entry(
            ContextMenuEntry::new("Reveal in File Manager")
                .on_press(map(MenuAction::RevealProject)),
        )
        .separator()
        .entry(ContextMenuEntry::new("Open Recent Project").disabled())
}

/// 分支按钮的下拉内容。
pub fn branch_menu<'a, Message: Clone + 'a>(
    position: iced::Point,
    map: impl Fn(MenuAction) -> Message + 'a,
) -> ContextMenu<Message> {
    ContextMenu::new(position)
        .entry(ContextMenuEntry::new("Copy Branch Name").on_press(map(MenuAction::CopyBranchName)))
        .separator()
        .entry(ContextMenuEntry::new("Branch Comparison").disabled())
}

/// 侧边栏切换按钮的图标：展开 = 面板内含线程列表的变体，收起 = 空面板。
fn sidebar_toggle_icon(sidebar_open: bool) -> aa_icons::IconName {
    if sidebar_open {
        aa_icons::IconName::ThreadsSidebarLeftOpen
    } else {
        aa_icons::IconName::ThreadsSidebarLeftClosed
    }
}

/// 渲染标题栏内容（左边那一串）：应用菜单 + 侧边栏切换 + 项目名 + 分支。
///
/// 上游 Linux 默认把菜单栏**收起**成单个 ☰（`show_menus` 默认 false，
/// `application_menu.rs` 的 collapsed 分支），点开的是**第一个菜单（File）**
/// 的下拉；且只要有一个菜单部署着（`all_menus_shown` 含 `handle.is_deployed()`），
/// 整条菜单栏就**展开**成 8 个菜单按钮 —— 点 ☰ 的视觉效果是「菜单栏展开了」，
/// 收起菜单后回到单个 ☰。`menus_expanded` 由宿主按「菜单栏菜单是否开着」递入。
///
/// ☰ 右边是**侧边栏切换按钮**：图标随状态切换（打开 =
/// `ThreadsSidebarLeftOpen`，收起 = `ThreadsSidebarLeftClosed`），点击发
/// `MenuAction::ToggleSidebar` —— 与上游侧边栏顶部关闭按钮（sidebar.rs 的
/// `sidebar-close-toggle`）和状态栏打开按钮（status_bar.rs 的
/// `toggle-workspace-sidebar`）同一对图标、同一个动作。
///
/// 窗口框架（拖拽、窗口按钮）由 [`aa_ui_iced::TitleBar`] 提供 —— 宿主把这里的
/// 结果塞进它的 `left` 插槽，user menu 按钮（[`user_menu_button`]）塞进 `right`。
pub fn view<'a, Host: Clone + 'a>(
    state: &'a TitleBar,
    theme: &'a AppTheme,
    menus_expanded: bool,
    sidebar_open: bool,
    on_message: impl Fn(Message) -> Host + 'a,
) -> Element<'a, Host> {
    let on_message: Rc<dyn Fn(Message) -> Host + 'a> = Rc::new(on_message);

    let mut bar = row![].align_y(Alignment::Center).spacing(MENU_GAP);

    if menus_expanded {
        // 展开态：8 个菜单按钮 + 悬停换菜单（上游 `render_standard_menu` +
        // `on_hover`；那条路只在「已经有一个菜单开着」时生效，宿主把守）。
        for kind in MenuKind::ALL {
            let on_message = Rc::clone(&on_message);
            let on_hover = Rc::clone(&on_message);
            // 包一层 `mouse_area` 只为了拿 `on_enter`（`button` 不发悬停消息）：
            // 它先把事件交给里面的按钮，按钮没吃掉的才轮到自己，所以点击照旧。
            bar = bar.push(
                mouse_area(
                    aa_ui_iced::Button::new(
                        kind.label(),
                        Some(on_message(Message::ShowMenu(kind))),
                    )
                    .into_element(theme),
                )
                .on_enter(on_hover(Message::HoverMenu(kind))),
            );
        }
    } else {
        // 收起态：单个 ☰（上游 `render_application_menu` 的 collapsed 分支，
        // `IconButton` + `IconName::Menu` + `IconSize::Small`——14px，与上游同
        // 款尺寸；三条线的像素对齐修正由 `Icon` 的 `icon_handle` 处理）。
        let on_show = Rc::clone(&on_message);
        bar = bar.push(
            aa_ui_iced::IconButton::new(
                aa_icons::IconName::Menu,
                Some(on_show(Message::ShowMenu(MenuKind::App))),
            )
            .icon_size(aa_ui_iced::IconSize::Small)
            .into_element(theme),
        );
    }

    // 侧边栏切换：图标随状态切换（打开=面板内含线程列表的变体），点击
    // 走 View 菜单同一个 `ToggleSidebar` 动作。
    let on_toggle = Rc::clone(&on_message);
    bar = bar.push(
        container(
            aa_ui_iced::IconButton::<Host>::new(
                sidebar_toggle_icon(sidebar_open),
                Some(on_toggle(Message::ToggleSidebar)),
            )
            .icon_size(aa_ui_iced::IconSize::Small)
            .into_element(theme),
        )
        .id(sidebar_toggle_button_id()),
    );

    if let Some(name) = state.display_project_name() {
        let on_message = Rc::clone(&on_message);
        bar = bar.push(
            aa_ui_iced::Button::new(name, Some(on_message(Message::ShowProjectMenu)))
                .end_icon(aa_icons::IconName::ChevronDown)
                .into_element(theme),
        );
    }

    if let Some(branch) = state.display_branch() {
        let on_message = Rc::clone(&on_message);
        bar = bar.push(
            aa_ui_iced::Button::new(branch, Some(on_message(Message::ShowBranchMenu)))
                .start_icon_muted(aa_icons::IconName::GitBranch)
                .into_element(theme),
        );
    }

    bar.into()
}

/// 右端的 user menu 按钮。
///
/// 上游 `render_user_menu_button`：登录且开了头像设置时触发器是头像，**未登录
/// 是一个 ChevronDown 图标** —— 且未登录菜单照常能打开（账号相关的条目才包在
/// 登录态里）。aa-term 还没有账号系统，固定走未登录形态。
pub fn user_menu_button<'a, Host: Clone + 'a>(
    theme: &'a AppTheme,
    on_message: impl Fn(Message) -> Host + 'a,
) -> Element<'a, Host> {
    // iced 的 `button` 不收 id；套零内边距容器挂上，测试按 id 找/点它。
    container(
        aa_ui_iced::IconButton::new(
            aa_icons::IconName::ChevronDown,
            Some(on_message(Message::ShowUserMenu)),
        )
        .icon_size(aa_ui_iced::IconSize::Small)
        .into_element(theme),
    )
    .id(user_menu_button_id())
    .into()
}

/// 右端的 Sign In 按钮（上游 `render_sign_in_button`：未登录且开了
/// `show_sign_in` 时显示的文字按钮）。aa-term 还没有账号系统，**置灰**
/// 占位 —— 形状与上游一致（`Button` 默认样式 + `LabelSize::Small`）。
pub fn sign_in_button<'a, Host: Clone + 'a>(
    theme: &'a AppTheme,
    on_message: impl Fn(Message) -> Host + 'a,
) -> Element<'a, Host> {
    aa_ui_iced::Button::new("Sign In", Some(on_message(Message::SignIn)))
        .label_size(aa_ui_iced::LabelSize::Small)
        .into_element(theme)
}

/// user menu 触发按钮的控件 id。
pub fn user_menu_button_id() -> iced::widget::Id {
    iced::widget::Id::new("user-menu-trigger")
}

/// 侧边栏切换按钮的控件 id。
pub fn sidebar_toggle_button_id() -> iced::widget::Id {
    iced::widget::Id::new("sidebar-toggle-trigger")
}

/// User menu 的下拉内容（未登录形态）。
///
/// 条目照上游 `render_user_menu_button` 菜单体去掉登录态部分（用户名、组织
/// 切换、Sign Out）后的形状：Settings / Keymap / Themes… / Icon Themes… /
/// Extensions 五条，之间无分隔线。aa-term 还没有对应的动作系统，照仓库惯例
/// **置灰显示**而不是省略；上游 `ai_enabled` 才有的 Panel Layout 子菜单不搬。
pub fn user_menu<'a, Host: Clone + 'a>(position: iced::Point) -> ContextMenu<Host> {
    ContextMenu::new(position)
        .entry(ContextMenuEntry::new("Settings").disabled())
        .entry(ContextMenuEntry::new("Keymap").disabled())
        .entry(ContextMenuEntry::new("Themes…").disabled())
        .entry(ContextMenuEntry::new("Icon Themes…").disabled())
        .entry(ContextMenuEntry::new("Extensions").disabled())
}

/// 菜单之间、菜单与项目名之间的间距 —— 上游 `gap_0p5()`（2px）。
const MENU_GAP: f32 = 2.0;

/// 超长截断（上游用 `util::truncate_and_trailoff`）。
fn truncate(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut truncated: String = text.chars().take(max.saturating_sub(1)).collect();
    truncated.push('…');
    truncated
}

#[cfg(test)]
mod tests {
    use super::*;

    static THEME: std::sync::LazyLock<AppTheme> = std::sync::LazyLock::new(AppTheme::dark);

    /// 左右相邻的菜单：逐项往前、到两头绕回去（上游
    /// `navigate_menus_in_direction`）。
    #[test]
    fn menus_wrap_around_when_navigating() {
        assert_eq!(MenuKind::App.neighbour(1), MenuKind::File);
        assert_eq!(MenuKind::File.neighbour(1), MenuKind::Edit);
        assert_eq!(MenuKind::Edit.neighbour(-1), MenuKind::File);
        assert_eq!(
            MenuKind::Help.neighbour(1),
            MenuKind::App,
            "最后一个往右回第一个"
        );
        assert_eq!(
            MenuKind::File.neighbour(-1),
            MenuKind::App,
            "File 往左到 App"
        );
        assert_eq!(
            MenuKind::App.neighbour(-1),
            MenuKind::Help,
            "第一个往左到最后一个"
        );
        // 不绕圈的多步（上游只能一步一步走，这里按项数取模）。
        assert_eq!(MenuKind::View.neighbour(2), MenuKind::Run);
        assert_eq!(
            MenuKind::Window.neighbour(-2),
            MenuKind::Go,
            "往回负步要算对"
        );
        // 跨过端点：Window 往后两步越过 Help，回到 App。
        assert_eq!(MenuKind::Window.neighbour(2), MenuKind::App);
    }

    /// 一个「从某个目录出发」的标题栏状态。
    fn title_bar() -> TitleBar {
        let mut bar = TitleBar::new();
        bar.set_project_at(&temp_dir_with_branch("title_bar", "feature/标题栏"));
        bar
    }

    /// 造一个带 `.git/HEAD` 的临时目录。
    fn temp_dir_with_branch(name: &str, branch: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aa_title_bar_{name}_{}_{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".git")).expect("建 .git");
        std::fs::write(dir.join(".git/HEAD"), format!("ref: refs/heads/{branch}\n"))
            .expect("写 HEAD");
        dir
    }

    /// 展开态（菜单开着时）8 个菜单按钮按 zed 顺序渲染。
    #[test]
    fn the_menu_bar_shows_zed_menus_in_order() {
        let bar = title_bar();
        let mut ui = iced_test::simulator(view(&bar, &THEME, true, false, |message| message));
        for kind in MenuKind::ALL {
            assert!(
                ui.find(kind.label()).is_ok(),
                "菜单栏上应有 {}",
                kind.label()
            );
        }
    }

    /// 展开态点某个菜单，报出是哪一个（宿主据此弹它的下拉）。
    #[test]
    fn clicking_a_menu_reports_which_one() {
        let bar = title_bar();
        let mut ui = iced_test::simulator(view(&bar, &THEME, true, false, |message| message));
        assert!(ui.click("View").is_ok(), "点得到 View");
        let messages: Vec<Message> = ui.into_messages().collect();
        assert_eq!(messages, vec![Message::ShowMenu(MenuKind::View)]);
    }

    /// 收起态（默认）：菜单名不是常显按钮，只有一个 ☰ 图标按钮 —— 它没有
    /// 可查的文本，只查菜单名缺席。
    #[test]
    fn the_menu_bar_collapses_into_a_hamburger_by_default() {
        let bar = title_bar();
        let mut ui = iced_test::simulator(view(&bar, &THEME, false, false, |message| message));
        for kind in MenuKind::ALL {
            assert!(
                ui.find(kind.label()).is_err(),
                "收起态不该有常显的 {} 按钮",
                kind.label()
            );
        }
    }

    #[test]
    fn the_view_menu_toggles_the_sidebar() {
        let menu = menu(MenuKind::View, iced::Point::ORIGIN, |action| action);
        let mut ui = iced_test::simulator(menu.overlay(&THEME, MenuAction::Copy));
        assert!(ui.click("Toggle Sidebar").is_ok());
        let messages: Vec<MenuAction> = ui.into_messages().collect();
        assert_eq!(messages, vec![MenuAction::ToggleSidebar]);
    }

    /// 标题栏上的侧边栏切换按钮：图标随展开状态切换，点击发 `ToggleSidebar`。
    #[test]
    fn the_sidebar_toggle_button_switches_icon_and_reports_toggle_sidebar() {
        assert_eq!(
            sidebar_toggle_icon(true),
            aa_icons::IconName::ThreadsSidebarLeftOpen,
            "展开态用带线程列表的面板图标"
        );
        assert_eq!(
            sidebar_toggle_icon(false),
            aa_icons::IconName::ThreadsSidebarLeftClosed,
            "收起态用空面板图标"
        );

        let bar = title_bar();
        let mut ui = iced_test::simulator(view(&bar, &THEME, false, false, |message| message));
        assert!(
            ui.find(sidebar_toggle_button_id()).is_ok(),
            "收起态也应画出侧边栏切换按钮"
        );
        assert!(
            ui.click(sidebar_toggle_button_id()).is_ok(),
            "点得到切换按钮"
        );
        let messages: Vec<Message> = ui.into_messages().collect();
        assert_eq!(messages, vec![Message::ToggleSidebar]);
    }

    /// 置灰的条目照上游显示，但点不动。
    #[test]
    fn entries_without_a_backend_are_disabled() {
        let menu = menu(MenuKind::File, iced::Point::ORIGIN, |action| action);
        let mut ui = iced_test::simulator(menu.overlay(&THEME, MenuAction::Copy));
        assert!(ui.find("New Window").is_ok(), "照上游显示（不省略）");
        assert!(ui.click("New Window").is_ok(), "画出来了就点得到");
        let messages: Vec<MenuAction> = ui.into_messages().collect();
        assert!(messages.is_empty(), "置灰条目不产消息：{messages:?}");
    }

    #[test]
    fn the_file_menu_starts_a_thread_and_quits() {
        let file_menu = menu(MenuKind::File, iced::Point::ORIGIN, |action| action);
        let mut ui = iced_test::simulator(file_menu.overlay(&THEME, MenuAction::Copy));
        assert!(ui.click("New Thread").is_ok());
        let messages: Vec<MenuAction> = ui.into_messages().collect();
        assert_eq!(messages, vec![MenuAction::NewThread]);

        // File > Quit 与 Window > Close Window 是同一个动作（单窗口应用里关掉最后
        // 一个窗口就是退出）。
        let quit_menu = menu(MenuKind::File, iced::Point::ORIGIN, |action| action);
        let mut ui = iced_test::simulator(quit_menu.overlay(&THEME, MenuAction::Copy));
        assert!(ui.click("Quit").is_ok());
        let messages: Vec<MenuAction> = ui.into_messages().collect();
        assert_eq!(messages, vec![MenuAction::CloseWindow]);
    }

    #[test]
    fn the_edit_and_window_menus_carry_their_actions() {
        for (kind, label, action) in [
            (MenuKind::Edit, "Copy", MenuAction::Copy),
            (MenuKind::Edit, "Paste", MenuAction::Paste),
            (MenuKind::Window, "Minimize", MenuAction::Minimize),
            (MenuKind::Window, "Maximize", MenuAction::Maximize),
            (MenuKind::Window, "Close Window", MenuAction::CloseWindow),
        ] {
            let menu = menu(kind, iced::Point::ORIGIN, |action| action);
            let mut ui = iced_test::simulator(menu.overlay(&THEME, MenuAction::Copy));
            assert!(ui.click(label).is_ok(), "{kind:?} 里点得到 {label}");
            let messages: Vec<MenuAction> = ui.into_messages().collect();
            assert_eq!(messages, vec![action], "{kind:?} > {label}");
        }
    }

    #[test]
    fn the_project_name_and_branch_are_shown() {
        let bar = title_bar();
        let mut ui = iced_test::simulator(view(&bar, &THEME, false, false, |message| message));

        // 夹具的目录名带进程号/线程号，超过上限会被截断 —— 查的就是画出来的那个
        // 名字（顺带钉住截断行为）。
        let name = bar.display_project_name().expect("有项目名");
        assert!(ui.find(name.as_str()).is_ok(), "项目名要画出来");
        assert!(ui.find("feature/标题栏").is_ok(), "分支要画出来");
        // 图标是 SVG（项目名带下拉箭头、分支带 GitBranch），没有可查的文本。
    }

    #[test]
    fn clicking_the_project_name_and_branch_reports_the_right_menu() {
        let bar = title_bar();

        let mut ui = iced_test::simulator(view(&bar, &THEME, false, false, |message| message));
        let name = bar.display_project_name().expect("有项目名");
        assert!(ui.click(name.as_str()).is_ok());
        let messages: Vec<Message> = ui.into_messages().collect();
        assert_eq!(messages, vec![Message::ShowProjectMenu]);

        let mut ui = iced_test::simulator(view(&bar, &THEME, false, false, |message| message));
        assert!(ui.click("feature/标题栏").is_ok());
        let messages: Vec<Message> = ui.into_messages().collect();
        assert_eq!(messages, vec![Message::ShowBranchMenu]);
    }

    #[test]
    fn the_project_and_branch_menus_carry_their_actions() {
        for (menu, label, action) in [
            (
                project_menu(iced::Point::ORIGIN, |action| action),
                "Copy Project Path",
                MenuAction::CopyProjectPath,
            ),
            (
                project_menu(iced::Point::ORIGIN, |action| action),
                "Reveal in File Manager",
                MenuAction::RevealProject,
            ),
            (
                branch_menu(iced::Point::ORIGIN, |action| action),
                "Copy Branch Name",
                MenuAction::CopyBranchName,
            ),
        ] {
            let mut ui = iced_test::simulator(menu.overlay(&THEME, MenuAction::Copy));
            assert!(ui.click(label).is_ok(), "点得到 {label}");
            let messages: Vec<MenuAction> = ui.into_messages().collect();
            assert_eq!(messages, vec![action], "{label}");
        }
    }

    #[test]
    fn a_directory_outside_a_repo_has_a_name_but_no_branch() {
        let dir = std::env::temp_dir().join(format!(
            "aa_title_bar_no_repo_{}_{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("建目录");

        let mut bar = TitleBar::new();
        assert!(bar.set_project_at(&dir), "第一次设必然有变化");
        assert_eq!(
            bar.project_name().map(str::to_owned),
            worktree::project_name(&dir)
        );
        assert_eq!(bar.branch(), None, "不在仓库里就没有分支");
        assert!(!bar.set_project_at(&dir), "同样的目录再设一次不算变化");
    }

    #[test]
    fn long_names_are_truncated_with_an_ellipsis() {
        assert_eq!(truncate("short", 40), "short");
        let long: String = "x".repeat(60);
        let truncated = truncate(&long, 40);
        assert_eq!(truncated.chars().count(), 40);
        assert!(truncated.ends_with('…'));
    }
}
