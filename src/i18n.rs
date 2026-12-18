//! Application strings. UI language is independent of each buffer's syntax.
use crate::document::FileProblem;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum UiLanguage {
    #[default]
    Chinese,
    English,
}

impl UiLanguage {
    pub fn scheme_name(self, id: &str) -> &str {
        match id {
            "paper" => self.paper(),
            "classic" => self.classic(),
            "graphite" => self.graphite(),
            "lagoon" => self.lagoon(),
            _ => id,
        }
    }
}

// Each entry must supply both translations. Dynamic messages are typed below.
macro_rules! messages {
    ($($key:ident: $zh:literal, $en:literal;)*) => {
        impl UiLanguage {
            $(pub fn $key(self) -> &'static str {
                match self {
                    Self::Chinese => $zh,
                    Self::English => $en,
                }
            })*
        }
    };
}

messages! {
    code: "zh-CN", "en";
    name: "简体中文", "English";
    settings_menu: "设置…", "Settings…";
    settings: "设置", "Settings";
    code_editing: "代码编辑", "Code Editing";
    ui_language: "界面语言", "Display Language";
    preference_failed: "未能保存界面语言，本次有效。", "Language setting not saved";
    window_failed: "无法打开 Nodepad 窗口。", "Could not open the Nodepad window.";
    file: "文件", "File";
    edit: "编辑", "Edit";
    search: "搜索", "Search";
    previous_match: "上一个匹配", "Previous Match";
    next_match: "下一个匹配", "Next Match";
    match_case: "区分大小写", "Match Case";
    regex: "正则表达式", "Regular Expression";
    invalid_regex: "正则表达式无效", "Invalid regular expression";
    invalid_capture: "替换引用了不存在的捕获组", "Unknown capture group in replacement";
    replacement_limit: "替换结果过大，请缩短替换内容", "Replacement too large. Shorten the replacement.";
    regex_limit: "匹配超过 10,000 处，请缩小查找范围", "More than 10,000 matches. Refine the pattern.";
    whole_word: "全词匹配", "Whole Word";
    close_find: "关闭查找", "Close Find";
    replace_all: "全部替换", "Replace All";
    find: "查找", "Find";
    replace: "替换", "Replace";
    view: "视图", "View";
    encoding: "编码", "Encoding";
    open_as: "按编码打开…", "Open with Encoding…";
    reload_as: "按编码重新打开", "Reopen with Encoding";
    detect_encoding: "自动识别", "Auto Detect";
    save_encoding: "保存编码", "Save with Encoding";
    line_endings: "换行符", "Line Endings";
    language: "语言", "Language";
    tools: "工具", "Tools";
    help: "帮助", "Help";
    shortcuts: "常用快捷键", "Keyboard shortcuts";
    toolbar: "工具栏", "Toolbar";
    full: "完整", "Full";
    compact: "紧凑", "Compact";
    hidden: "隐藏", "Hidden";
    customize: "自定义工具栏", "Customize Toolbar";
    reset_tools: "恢复默认按钮", "Reset buttons";
    show_tabs: "显示标签栏", "Show Tab Bar";
    show_status: "显示状态栏", "Show Status Bar";
    show_numbers: "显示行号", "Show Line Numbers";
    show_tree: "显示文件树", "Show File Tree";
    focus_mode: "专注模式", "Focus Mode";
    exit_focus: "退出专注模式", "Exit Focus Mode";
    undo: "撤销", "Undo";
    redo: "重做", "Redo";
    cut: "剪切", "Cut";
    copy: "复制", "Copy";
    paste: "粘贴", "Paste";
    spaces: "空格", "Spaces";
    insert_mode: "插入", "Insert";
    more: "更多", "More";
    appearance: "外观", "Appearance";
    appearance_title: "外观与排版", "Appearance";
    close_panel: "关闭外观面板", "Close appearance";
    theme: "明暗模式", "Mode";
    scheme: "界面主题", "Theme";
    paper: "纸张", "Paper";
    graphite: "石墨", "Graphite";
    theme_default: "默认", "Default";
    import_theme: "导入…", "Import…";
    export_theme: "导出…", "Export…";
    reload_theme: "重新加载主题", "Reload theme";
    theme_fallback: "无法读取上次的主题，已使用纸张。", "Last theme unavailable. Using Paper.";
    theme_failed: "主题操作失败", "Theme operation failed";
    theme_exists: "同名文件已存在，请另选文件名。", "File already exists. Choose another name.";
    theme_invalid: "请使用有效的 Nodepad 主题 JSON 文件，大小不超过 64 KiB。", "Choose a valid Nodepad theme JSON file up to 64 KiB.";
    system: "跟随系统", "System";
    light: "浅色", "Light";
    dark: "深色", "Dark";
    palette: "代码配色", "Syntax colors";
    classic: "经典", "Classic";
    lagoon: "海湾", "Lagoon";
    dusk: "暮霞", "Dusk";
    code_font: "正文字体", "Editor font";
    automatic: "自动", "Auto";
    font_hint: "仅列出中英文宽度为 2∶1 的字体", "Only fonts with 2∶1 CJK spacing";
    font_size: "字号", "Font size";
    zoom_in: "放大正文", "Zoom in";
    zoom_out: "缩小正文", "Zoom out";
    zoom_reset: "恢复默认字号", "Reset zoom";
    tab_width: "Tab 宽度", "Tab width";
    soft_wrap: "自动换行", "Word wrap";
    wrap_this_file: "自动换行（仅此文件）", "Word wrap (this file)";
    large_wrapped: "大文件 · 自动折行", "Large file · Wrap on";
    large_unwrapped: "大文件 · 不折行", "Large file · Wrap off";
    show_spaces: "显示空格和制表符", "Show spaces and tabs";
    show_endings: "显示行尾符号", "Show line endings";
    auto_close: "自动补全括号和引号", "Auto-close Brackets and Quotes";
    indent_guides: "显示缩进参考线", "Show Indent Guides";
    settings_failed: "未能保存编辑设置，本次有效。", "Editor settings not saved";
    folding: "代码折叠", "Code Folding";
    fold: "折叠当前代码块", "Fold Block";
    unfold: "展开当前代码块", "Unfold Block";
    fold_all: "全部折叠", "Fold All";
    unfold_all: "全部展开", "Unfold All";
    select_next: "选中下一个同名词", "Select Next Occurrence";
    select_all_words: "选中所有同名词", "Select All Occurrences";
    cursor_above: "向上添加光标", "Add Cursor Above";
    cursor_below: "向下添加光标", "Add Cursor Below";
    too_many_matches: "匹配过多，选区保持不变", "Too many matches. Selection unchanged";
    toggle_comment: "切换行注释", "Toggle Line Comment";
    move_up: "上移行", "Move Line Up";
    move_down: "下移行", "Move Line Down";
    duplicate_lines: "向下复制行", "Duplicate Line";
    delete_lines: "删除行", "Delete Line";
    indent_lines: "增加缩进", "Indent Lines";
    outdent_lines: "减少缩进", "Outdent Lines";
    new_file: "新建", "New";
    open: "打开文件…", "Open File…";
    save: "保存", "Save";
    saving: "保存中…", "Saving…";
    save_as: "另存为", "Save As";
    save_as_dialog: "另存为…", "Save As…";
    close_tab: "关闭标签", "Close Tab";
    recent: "最近打开", "Recent Files";
    no_recent: "暂无记录", "No Recent Files";
    clear_recent: "清空最近记录", "Clear Recent Files";
    clear_failed: "无法清空最近记录", "Could not clear recent files";
    untitled: "未命名", "Untitled";
    default_filename: "未命名.txt", "Untitled.txt";
    new_tab: "新建标签", "New Tab";
    all_tabs: "所有标签", "All Tabs";
    open_documents: "已打开的文档", "Open Documents";
    contents: "正文", "Document Text";
    read_only: "只读", "Read-only";
    mixed: "混合换行", "Mixed";
    plain_text: "纯文本", "Plain Text";
    syntax: "切换语法高亮", "Select Syntax";
    line: "行号", "Line";
    go_to_line: "跳转到行", "Go to Line";
    go: "跳转", "Go";
    cancel: "取消", "Cancel";
    ok: "确定", "OK";
    discard: "放弃", "Discard";
    discard_warning: "选择放弃将丢失未保存的修改。", "Discarding will erase your edits.";
    file_deleted: "磁盘文件已删除", "File deleted on disk";
    file_changed: "文件已在外部修改", "File changed on disk";
    keep: "保留当前", "Keep Current";
    reload: "重新加载", "Reload";
    reload_question: "要从磁盘重新加载吗？", "Reload from disk?";
    reload_warning: "重新加载将丢失当前未保存的修改。", "Reloading will erase your edits.";
    reload_cancelled: "已取消重新加载", "Reload cancelled";
    reload_edited: "读取期间正文发生变化，已保留当前编辑。", "Text changed. Your edits were kept.";
    original_deleted: "原文件已被删除", "Original file deleted";
    recreate_question: "要在原位置重新创建文件吗？", "Recreate the file in the same place?";
    recreate: "重新创建", "Recreate";
    overwrite: "覆盖", "Overwrite";
    overwrite_warning: "覆盖将丢失磁盘上的更改。", "Overwriting will erase disk changes.";
    open_failed: "无法打开文件", "Could not open file";
    picker_failed: "无法使用系统文件选择器。", "The file picker is unavailable.";
    save_picker_failed: "无法打开保存对话框。", "Could not open the save dialog.";
    already_open: "文件已在其他标签中打开，请换一个路径。", "File open in another tab.\nChoose a different path.";
    save_failed: "保存失败，请重试或另存为。", "Save failed. Try Save As.";
    invalid_encoding: "无法按此编码读取。请在“编码”\n菜单试用 UTF-8、GBK、\nGB18030 或 UTF-16。", "Cannot decode this file.\nIn Encoding, try UTF-8, GBK,\nGB18030 or UTF-16.";
    cannot_gbk: "GBK 不支持部分字符。\n请改用 UTF-8 或 GB18030。", "GBK cannot encode this text.\nTry UTF-8 or GB18030.";
    cannot_gb18030: "GB18030 无法无损保存。\n请改用 UTF-8。", "Cannot save as GB18030.\nTry UTF-8.";
    not_found: "文件不存在。", "File not found.";
    not_file: "请选择普通文件，暂不支持目录或设备。", "Choose a regular file.";
    mixed_read_only: "文件混用换行符，仅供读取。", "Mixed line endings. Read-only.";
    target_read_only: "目标文件为只读。", "The destination is read-only.";
}

impl UiLanguage {
    pub const ALL: [Self; 2] = [Self::Chinese, Self::English];

    fn path() -> Option<PathBuf> {
        dirs::data_local_dir().map(|dir| dir.join("Nodepad").join("locale"))
    }

    pub fn load() -> Self {
        Self::path().as_deref().map(Self::read).unwrap_or_default()
    }

    fn read(path: &Path) -> Self {
        let Ok(code) = fs::read_to_string(path) else {
            return Self::default();
        };
        Self::ALL
            .into_iter()
            .find(|lang| lang.code() == code.trim())
            .unwrap_or_default()
    }

    pub fn persist(self) -> io::Result<()> {
        if cfg!(test) {
            return Ok(());
        }
        let path = Self::path().ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
        self.write(&path)
    }

    fn write(self, path: &Path) -> io::Result<()> {
        crate::settings::write_preference(path, self.code().as_bytes())
    }

    pub fn file_problem(self, problem: &FileProblem) -> &'static str {
        match problem {
            FileProblem::NotFile => self.not_file(),
            FileProblem::MixedEndings => self.mixed_read_only(),
            FileProblem::ReadOnly => self.target_read_only(),
            FileProblem::Unrepresentable(crate::document::Encoding::Gbk) => self.cannot_gbk(),
            FileProblem::Unrepresentable(_) => self.cannot_gb18030(),
        }
    }

    pub fn io_error(self, error: &io::Error) -> String {
        match error
            .get_ref()
            .and_then(|err| err.downcast_ref::<FileProblem>())
        {
            Some(problem) => self.file_problem(problem).into(),
            None => error.to_string(),
        }
    }

    pub fn match_limit(self, limit: usize) -> String {
        match self {
            Self::Chinese => {
                format!("一次最多选择 {limit} 处。请用 Ctrl+D 逐个选择，或用 Ctrl+H 查找替换。")
            }
            Self::English => format!(
                "Select up to {limit} occurrences. Use Ctrl+D to select individually or Ctrl+H to replace."
            ),
        }
    }

    pub fn cursor_count(self, count: usize) -> String {
        match self {
            Self::Chinese => format!("{count} 个光标"),
            Self::English => format!("{count} cursors"),
        }
    }

    pub fn position(self, line: u32, column: u32) -> String {
        match self {
            Self::Chinese => format!("行 {line}，列 {column}"),
            Self::English => format!("Ln {line}, Col {column}"),
        }
    }

    pub fn close_named(self, name: &str) -> String {
        match self {
            Self::Chinese => format!("关闭{name}"),
            Self::English => format!("Close {name}"),
        }
    }

    pub fn read_only_title(self, name: &str) -> String {
        match self {
            Self::Chinese => format!("{name}（只读）"),
            Self::English => format!("{name} (read-only)"),
        }
    }

    pub fn save_question(self, name: &str) -> String {
        // Keep the native prompt short enough for the smallest window.
        let long = name.chars().count() > 9
            || (self == Self::English
                && name
                    .chars()
                    .map(|c| if c.is_ascii() { 1 } else { 2 })
                    .sum::<usize>()
                    > 11);
        match (self, long) {
            (Self::Chinese, true) => "要保存对当前文件的修改吗？".into(),
            (Self::Chinese, false) => format!("要保存对“{name}”的修改吗？"),
            (Self::English, true) => "Save changes to this file?".into(),
            (Self::English, false) => format!("Save changes to “{name}”?"),
        }
    }

    pub fn open_failures(self, count: usize) -> String {
        match (self, count) {
            (_, 1) => self.open_failed().into(),
            (Self::Chinese, _) => format!("有 {count} 个文件无法打开"),
            (Self::English, _) => format!("Could not open {count} files"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preference_round_trips_and_falls_back_safely() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Nodepad/locale");
        assert_eq!(UiLanguage::read(&path), UiLanguage::Chinese);
        for lang in [UiLanguage::English, UiLanguage::Chinese] {
            lang.write(&path).unwrap();
            assert_eq!(UiLanguage::read(&path), lang);
        }
        for invalid in [b"unknown".as_slice(), b"", &[0xff]] {
            fs::write(&path, invalid).unwrap();
            assert_eq!(UiLanguage::read(&path), UiLanguage::Chinese);
        }
        assert!(UiLanguage::English.write(dir.path()).is_err());
    }
}
