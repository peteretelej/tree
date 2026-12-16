use serde::Deserialize;
use std::{collections::HashMap, fs, path::Path};

#[derive(Deserialize)]
struct IconTheme {
    extensions: HashMap<String, String>,
    well_known: HashMap<String, String>,
    icons: HashMap<String, String>,
}

pub struct IconManager {
    theme: IconTheme,
}

impl IconManager {
    pub fn new() -> Self {
        Self {
            theme: Self::load_default_theme(),
        }
    }

    pub fn from_file(path: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let data = fs::read_to_string(path)?;
        let theme: IconTheme = serde_json::from_str(&data)?;
        Ok(Self { theme })
    }

    fn load_default_theme() -> IconTheme {
        IconTheme {
            well_known: HashMap::from([
                ("cargo.toml".into(), "📦".into()),
                ("package.json".into(), "📦".into()),
                ("readme.md".into(), "📖".into()),
                ("dockerfile".into(), "🐳".into()),
                ("makefile".into(), "⚙️".into()),
                (".gitignore".into(), "🙈".into()),
                (".gitattributes".into(), "🙈".into()),
                ("license".into(), "📄".into()),
                ("changelog".into(), "📝".into()),
                ("contributing".into(), "🤝".into()),
                ("code_of_conduct".into(), "📋".into()),
            ]),
            extensions: HashMap::from([
                ("rs".into(), "🦀".into()),
                ("py".into(), "🐍".into()),
                ("js".into(), "📜".into()),
                ("ts".into(), "📘".into()),
                ("jsx".into(), "⚛️".into()),
                ("tsx".into(), "⚛️".into()),
                ("html".into(), "🌐".into()),
                ("css".into(), "🎨".into()),
                ("scss".into(), "🎨".into()),
                ("sass".into(), "🎨".into()),
                ("json".into(), "📋".into()),
                ("xml".into(), "📄".into()),
                ("yaml".into(), "📄".into()),
                ("yml".into(), "📄".into()),
                ("toml".into(), "⚙️".into()),
                ("ini".into(), "⚙️".into()),
                ("cfg".into(), "⚙️".into()),
                ("conf".into(), "⚙️".into()),
                ("md".into(), "📖".into()),
                ("txt".into(), "📄".into()),
                ("log".into(), "📋".into()),
                ("sql".into(), "🗄️".into()),
                ("sh".into(), "🐚".into()),
                ("bash".into(), "🐚".into()),
                ("zsh".into(), "🐚".into()),
                ("fish".into(), "🐟".into()),
                ("ps1".into(), "💻".into()),
                ("bat".into(), "💻".into()),
                ("cmd".into(), "💻".into()),
                ("exe".into(), "⚙️".into()),
                ("dll".into(), "⚙️".into()),
                ("so".into(), "⚙️".into()),
                ("dylib".into(), "⚙️".into()),
                ("jar".into(), "☕".into()),
                ("war".into(), "☕".into()),
                ("ear".into(), "☕".into()),
                ("class".into(), "☕".into()),
                ("java".into(), "☕".into()),
                ("kt".into(), "🟣".into()),
                ("scala".into(), "🔴".into()),
                ("go".into(), "🐹".into()),
                ("php".into(), "🐘".into()),
                ("rb".into(), "💎".into()),
                ("pl".into(), "🐪".into()),
                ("lua".into(), "🌙".into()),
                ("r".into(), "📊".into()),
                ("m".into(), "🍎".into()),
                ("swift".into(), "🦉".into()),
                ("dart".into(), "🎯".into()),
                ("elm".into(), "🌳".into()),
                ("clj".into(), "🟢".into()),
                ("hs".into(), "🔷".into()),
                ("ml".into(), "🟠".into()),
                ("fs".into(), "🔵".into()),
                ("vb".into(), "🔵".into()),
                ("cs".into(), "🔵".into()),
                ("cpp".into(), "⚡".into()),
                ("c".into(), "⚡".into()),
                ("h".into(), "⚡".into()),
                ("hpp".into(), "⚡".into()),
                ("cc".into(), "⚡".into()),
                ("cxx".into(), "⚡".into()),
                ("png".into(), "🖼️".into()),
                ("jpg".into(), "🖼️".into()),
                ("jpeg".into(), "🖼️".into()),
                ("gif".into(), "🖼️".into()),
                ("svg".into(), "🎨".into()),
                ("ico".into(), "🖼️".into()),
                ("bmp".into(), "🖼️".into()),
                ("tiff".into(), "🖼️".into()),
                ("webp".into(), "🖼️".into()),
                ("mp4".into(), "🎬".into()),
                ("avi".into(), "🎬".into()),
                ("mov".into(), "🎬".into()),
                ("wmv".into(), "🎬".into()),
                ("flv".into(), "🎬".into()),
                ("webm".into(), "🎬".into()),
                ("mkv".into(), "🎬".into()),
                ("mp3".into(), "🎵".into()),
                ("wav".into(), "🎵".into()),
                ("flac".into(), "🎵".into()),
                ("aac".into(), "🎵".into()),
                ("ogg".into(), "🎵".into()),
                ("zip".into(), "📦".into()),
                ("rar".into(), "📦".into()),
                ("7z".into(), "📦".into()),
                ("tar".into(), "📦".into()),
                ("gz".into(), "📦".into()),
                ("bz2".into(), "📦".into()),
                ("xz".into(), "📦".into()),
                ("pdf".into(), "📕".into()),
                ("doc".into(), "📘".into()),
                ("docx".into(), "📘".into()),
                ("xls".into(), "📊".into()),
                ("xlsx".into(), "📊".into()),
                ("ppt".into(), "📽️".into()),
                ("pptx".into(), "📽️".into()),
                ("odt".into(), "📄".into()),
                ("ods".into(), "📊".into()),
                ("odp".into(), "📽️".into()),
                ("rtf".into(), "📄".into()),
                ("csv".into(), "📊".into()),
                ("tsv".into(), "📊".into()),
                ("db".into(), "🗄️".into()),
                ("sqlite".into(), "🗄️".into()),
                ("sqlite3".into(), "🗄️".into()),
                ("lock".into(), "🔒".into()),
                ("key".into(), "🔑".into()),
                ("pem".into(), "🔐".into()),
                ("crt".into(), "🔐".into()),
                ("p12".into(), "🔐".into()),
                ("pfx".into(), "🔐".into()),
            ]),
            icons: HashMap::from([("dir".into(), "📁".into()), ("file".into(), "📄".into())]),
        }
    }

    pub fn get_icon_for_path(&self, path: &Path) -> &str {
        self.get_icon_for_entry(path, path.is_dir())
    }

    /// Icon lookup for an entry whose type is already known. `--fromfile`
    /// entries describe paths that need not exist locally, so `path.is_dir()`
    /// cannot be trusted there.
    pub(crate) fn get_icon_for_entry(&self, path: &Path, is_dir: bool) -> &str {
        if is_dir {
            if let Some(icon) = self.theme.icons.get("dir") {
                return icon;
            }
            return "📁";
        }

        if let Some(name) = path.file_name().and_then(|s| s.to_str()) {
            let key = name.to_ascii_lowercase();
            if let Some(icon) = self.theme.well_known.get(&key) {
                return icon;
            }
        }

        if let Some(ext) = path.extension().and_then(|s| s.to_str()) {
            let key = ext.to_ascii_lowercase();
            if let Some(icon) = self.theme.extensions.get(&key) {
                return icon;
            }
        }

        if let Some(icon) = self.theme.icons.get("file") {
            return icon;
        }
        "📄"
    }
}

impl Default for IconManager {
    fn default() -> Self {
        Self::new()
    }
}
