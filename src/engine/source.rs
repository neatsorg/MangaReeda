// このファイルは RustMangaReader（Lycoris52、Apache License 2.0）のコードを元に改変したものです。

use crate::config::SourceMode;
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

pub const IMAGE_EXTENSIONS: [&str; 9] = [
    "png", "jpg", "jpeg", "bmp", "webp", "gif", "tiff", "tga", "avif",
];

/// Pages found in a ZIP/RAR archive or an image folder, in listing order.
pub struct Listing {
    pub mode: SourceMode,
    /// The archive itself, or the folder holding the images.
    pub root: PathBuf,
    /// Entry names for archives, full file paths for folders.
    pub images: Vec<String>,
    /// When a single image was opened, the page to start at.
    pub start_at: Option<String>,
}

/// ページを冊の中で見分ける名前（選んだ表紙の記録に使う）。書庫と PDF はページの名前のまま、
/// フォルダは冊のフォルダからの相対パス（冊のフォルダを動かしても記録が使えるように）
pub fn page_key(mode: SourceMode, root: &Path, name: &str) -> String {
    match mode {
        SourceMode::Folder => Path::new(name).strip_prefix(root).map_or_else(
            |_| name.to_owned(),
            |relative| relative.to_string_lossy().into_owned(),
        ),
        _ => name.to_owned(),
    }
}

/// Lists the pages of `path`. A single image file opens its whole folder.
/// PDFs are not handled here: their pages come from the loaded document.
/// Returns `None` when a ZIP archive cannot be opened at all.
/// `include_subfolders` が真なら、フォルダの下のサブフォルダの画像もページにする
pub fn list_images(path: &Path, include_subfolders: bool) -> Option<Listing> {
    let mut root = path.to_path_buf();
    let mut start_at = None;
    let mut images = Vec::new();
    let extension = path
        .extension()
        .map_or("".to_string(), |ext| ext.to_string_lossy().to_lowercase());
    let mode = match extension.as_str() {
        "zip" | "cbz" => {
            let file = File::open(path).ok()?;
            if let Ok(mut archive) = zip::ZipArchive::new(file) {
                for i in 0..archive.len() {
                    if let Ok(f) = archive.by_index_raw(i) {
                        let entry_name = zip_entry_name(&f);
                        let name = entry_name.to_lowercase();
                        if !is_mac_metadata_entry(&name)
                            && IMAGE_EXTENSIONS
                                .iter()
                                .any(|&e| name.ends_with(&format!(".{}", e)))
                        {
                            images.push(entry_name);
                        }
                    }
                }
            }
            SourceMode::Zip
        }
        "cbr" | "rar" => {
            if let Ok(archive) = unrar::Archive::new(path).open_for_listing() {
                for entry in archive {
                    if let Ok(e) = entry {
                        // Convert Option<&str> to String safely
                        if let Some(name_str) = e.filename.to_str() {
                            let name = name_str.to_string();
                            // Check if it's an image extension
                            if !is_mac_metadata_entry(&name)
                                && IMAGE_EXTENSIONS
                                    .iter()
                                    .any(|&e_ext| name.to_lowercase().ends_with(e_ext))
                            {
                                images.push(name);
                            }
                        }
                    }
                }
            }
            SourceMode::Rar
        }
        _ => {
            if path.is_file() {
                // Pivot: Use the folder containing this image as the source
                if let Some(parent) = path.parent() {
                    start_at = Some(path.to_string_lossy().to_string());
                    root = parent.to_path_buf();
                }
            }

            if root.is_dir() {
                collect_folder_images(&root, include_subfolders, &mut images);
            }
            SourceMode::Folder
        }
    };
    Some(Listing {
        mode,
        root,
        images,
        start_at,
    })
}

/// Mac が書庫やコピー先に勝手に作る付随データの名前か。`__MACOSX` フォルダと、
/// `._` で始まる AppleDouble ファイル（拡張子は元の画像と同じだが中身は画像ではない）
fn is_mac_metadata(name: &str) -> bool {
    name.eq_ignore_ascii_case("__MACOSX") || name.starts_with("._")
}

/// 書庫の中の名前（"a/b/c.png"）のどこかに Mac の付随データが含まれるか
fn is_mac_metadata_entry(name: &str) -> bool {
    name.split(['/', '\\']).any(is_mac_metadata)
}

/// 書庫の中の名前を文字として読む。ZIP は名前が UTF-8 かどうかを印で示すが、
/// 古い Mac の圧縮機能は UTF-8 なのに印を付けず、日本語の Windows は Shift_JIS で書く。
/// 印が無いと zip クレートは CP437 として読み、日本語が化ける。そこで中身から推し量り、
/// UTF-8 として正しければ UTF-8、Shift_JIS として正しければ Shift_JIS、どちらでもなければ zip クレートの読み方にする
fn decode_zip_name(raw: &[u8], fallback: &str) -> String {
    if let Ok(name) = std::str::from_utf8(raw) {
        return name.to_owned();
    }
    let (name, had_errors) = encoding_rs::SHIFT_JIS.decode_without_bom_handling(raw);
    if had_errors {
        fallback.to_owned()
    } else {
        name.into_owned()
    }
}

fn zip_entry_name<R: Read>(file: &zip::read::ZipFile<'_, R>) -> String {
    decode_zip_name(file.name_raw(), file.name())
}

fn is_image_file(path: &Path) -> bool {
    path.is_file()
        && !path
            .file_name()
            .is_some_and(|name| is_mac_metadata(&name.to_string_lossy()))
        && path.extension().is_some_and(|ext| {
            let ext = ext.to_string_lossy().to_lowercase();
            IMAGE_EXTENSIONS.contains(&ext.as_str())
        })
}

/// サブフォルダとして読むフォルダか。隠しフォルダと Mac の `__MACOSX`、
/// ループのおそれがあるシンボリックリンクは読まない
fn is_readable_subfolder(entry: &fs::DirEntry) -> bool {
    let name = entry.file_name().to_string_lossy().into_owned();
    entry.file_type().is_ok_and(|kind| kind.is_dir())
        && !name.starts_with('.')
        && !is_mac_metadata(&name)
}

fn collect_folder_images(folder: &Path, include_subfolders: bool, images: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if is_image_file(&path) {
            images.push(path.to_string_lossy().to_string());
        } else if include_subfolders && is_readable_subfolder(&entry) {
            collect_folder_images(&path, true, images);
        }
    }
}

/// `path` を開いたときに冊になるフォルダ。画像ファイルならそのフォルダ。書庫や PDF なら None
pub fn book_folder(path: &Path) -> Option<PathBuf> {
    if path.is_dir() {
        Some(path.to_path_buf())
    } else if is_image_file(path) {
        path.parent().map(Path::to_path_buf)
    } else {
        None
    }
}

/// フォルダの下に、画像の入ったサブフォルダがあるか（孫以下のフォルダも含む）
pub fn has_image_subfolders(folder: &Path) -> bool {
    let Ok(entries) = fs::read_dir(folder) else {
        return false;
    };
    entries.flatten().any(|entry| {
        if !is_readable_subfolder(&entry) {
            return false;
        }
        let mut images = Vec::new();
        collect_folder_images(&entry.path(), true, &mut images);
        !images.is_empty()
    })
}

/// 1ページ（画像1枚）として読む大きさの上限。書庫の中で小さく圧縮された巨大なデータ（zip 爆弾など）で
/// メモリを使い切らないように、これを超えるものは読まない
pub const MAX_PAGE_BYTES: u64 = 256 * 1024 * 1024;

/// `reader` を、`limit` を超えない範囲で読む。超えたら None
fn read_limited(reader: impl Read, limit: u64) -> Option<Vec<u8>> {
    let mut buffer = Vec::new();
    reader.take(limit + 1).read_to_end(&mut buffer).ok()?;
    (buffer.len() as u64 <= limit).then_some(buffer)
}

/// Reads page bytes out of a source, keeping a ZIP archive open across reads.
/// パスは自分で持つので、別スレッドに渡して使える
pub struct SourceReader {
    mode: SourceMode,
    path: PathBuf,
    zip: Option<zip::ZipArchive<File>>,
    /// 書庫の中の名前（[`zip_entry_name`] の読み方）から項目の番号へ。
    /// zip クレートの名前で見つからないときに初めて作る
    zip_indexes: Option<HashMap<String, usize>>,
}

impl SourceReader {
    pub fn open(mode: SourceMode, path: &Path) -> Self {
        let zip = if mode == SourceMode::Zip {
            File::open(path)
                .ok()
                .and_then(|f| zip::ZipArchive::new(f).ok())
        } else {
            None
        };
        Self {
            mode,
            path: path.to_path_buf(),
            zip,
            zip_indexes: None,
        }
    }

    /// 名前が `name` の項目の番号。まず zip クレートの名前で探し、無ければ読み直した名前で探す
    fn zip_index(&mut self, name: &str) -> Option<usize> {
        let archive = self.zip.as_mut()?;
        if let Some(index) = archive.index_for_name(name) {
            return Some(index);
        }
        let indexes = self.zip_indexes.get_or_insert_with(|| {
            (0..archive.len())
                .filter_map(|i| {
                    let file = archive.by_index_raw(i).ok()?;
                    Some((zip_entry_name(&file), i))
                })
                .collect()
        });
        indexes.get(name).copied()
    }

    /// `name` is an entry of [`Listing::images`]. PDF pages are rendered, not read.
    pub fn read(&mut self, name: &str) -> Option<Vec<u8>> {
        match self.mode {
            SourceMode::Folder => read_limited(File::open(name).ok()?, MAX_PAGE_BYTES),
            SourceMode::Zip => {
                let index = self.zip_index(name)?;
                let entry = self.zip.as_mut()?.by_index(index).ok()?;
                // 書いてある大きさで先に断り、実際に読む量も上限で切る（大きさの書き込みは偽れるので）
                if entry.size() > MAX_PAGE_BYTES {
                    return None;
                }
                read_limited(entry, MAX_PAGE_BYTES)
            }
            SourceMode::Rar => read_rar_entry(&self.path, name),
            SourceMode::Pdf => None,
        }
    }
}

pub fn read_entry(mode: SourceMode, path: &Path, name: &str) -> Option<Vec<u8>> {
    SourceReader::open(mode, path).read(name)
}

fn read_rar_entry(path: &Path, name: &str) -> Option<Vec<u8>> {
    let mut cursor = unrar::Archive::new(path)
        .open_for_processing()
        .ok()?
        .read_header()
        .ok()
        .flatten();
    loop {
        let e = cursor?;
        // Entries whose names are not valid UTF-8 can never match
        if e.entry().filename.to_str() == Some(name) {
            // 展開する前に、書いてある大きさで断る
            if e.entry().unpacked_size > MAX_PAGE_BYTES {
                return None;
            }
            return e.read().ok().map(|(bytes, _arc)| bytes);
        }
        cursor = e
            .skip()
            .ok()
            .and_then(|arc| arc.read_header().ok().flatten());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static NEXT_ID: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "manga-source-test-{}-{}",
                std::process::id(),
                NEXT_ID.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// 上限を超える大きさは、途中まで読んで断る（展開しきらない）
    #[test]
    fn pages_larger_than_the_limit_are_not_read() {
        let data = [0u8; 100];
        assert_eq!(read_limited(&data[..], 100).map(|b| b.len()), Some(100));
        assert_eq!(read_limited(&data[..], 99), None);
        // 終わりの無いデータでも、上限の少し先で止まる
        assert_eq!(read_limited(std::io::repeat(0), 1000), None);
    }

    fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let mut zip = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, data) in entries {
            zip.start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }

    #[test]
    fn zip_lists_only_images_and_reads_them() {
        let dir = TempDir::new();
        let archive = dir.0.join("book.CBZ");
        write_zip(
            &archive,
            &[
                ("p2.PNG", b"two"),
                ("notes.txt", b"skip"),
                ("sub/p1.jpg", b"one"),
            ],
        );

        let listing = list_images(&archive, false).unwrap();
        assert!(listing.mode == SourceMode::Zip);
        assert_eq!(listing.root, archive);
        assert_eq!(listing.images, ["p2.PNG", "sub/p1.jpg"]);
        assert_eq!(listing.start_at, None);

        let mut reader = SourceReader::open(SourceMode::Zip, &archive);
        assert_eq!(reader.read("sub/p1.jpg").as_deref(), Some(&b"one"[..]));
        assert_eq!(reader.read("p2.PNG").as_deref(), Some(&b"two"[..]));
        assert_eq!(reader.read("missing.png"), None);
        assert_eq!(
            read_entry(SourceMode::Zip, &archive, "p2.PNG").as_deref(),
            Some(&b"two"[..])
        );
    }

    #[test]
    fn mac_metadata_in_zip_is_not_a_page() {
        let dir = TempDir::new();
        let archive = dir.0.join("mac.zip");
        write_zip(
            &archive,
            &[
                ("book/01.jpg", b"one"),
                ("__MACOSX/book/._01.jpg", b"meta"),
                ("book/._02.jpg", b"meta"),
                ("book/02.jpg", b"two"),
            ],
        );
        let listing = list_images(&archive, false).unwrap();
        assert_eq!(listing.images, ["book/01.jpg", "book/02.jpg"]);
    }

    /// UTF-8 の印の無い名前（古い Mac の UTF-8、Windows の Shift_JIS）を、化けずに一覧して読める
    #[test]
    fn zip_names_without_the_utf8_flag_are_not_garbled() {
        let dir = TempDir::new();
        let archive = dir.0.join("names.zip");
        // 名前を生のバイト列で書くため、ZIP を手で組み立てる（無圧縮・UTF-8 の印なし）
        let utf8 = "第一話_001.jpg".as_bytes().to_vec();
        let (sjis, _, _) = encoding_rs::SHIFT_JIS.encode("漫画_002.jpg");
        let entries: Vec<(Vec<u8>, &[u8])> =
            vec![(utf8, b"one"), (sjis.into_owned(), b"two")];
        let crc = |data: &[u8]| {
            let mut crc = !0u32;
            for &byte in data {
                crc ^= byte as u32;
                for _ in 0..8 {
                    crc = if crc & 1 == 1 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
                }
            }
            !crc
        };
        let mut body = Vec::new();
        let mut central = Vec::new();
        for (name, data) in &entries {
            let offset = body.len() as u32;
            let common = |out: &mut Vec<u8>| {
                out.extend_from_slice(&20u16.to_le_bytes()); // 必要な版
                out.extend_from_slice(&0u16.to_le_bytes()); // フラグ（UTF-8 の印なし）
                out.extend_from_slice(&0u16.to_le_bytes()); // 無圧縮
                out.extend_from_slice(&[0; 4]); // 時刻
                out.extend_from_slice(&crc(data).to_le_bytes());
                out.extend_from_slice(&(data.len() as u32).to_le_bytes());
                out.extend_from_slice(&(data.len() as u32).to_le_bytes());
                out.extend_from_slice(&(name.len() as u16).to_le_bytes());
                out.extend_from_slice(&0u16.to_le_bytes()); // 拡張フィールド
            };
            body.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            common(&mut body);
            body.extend_from_slice(name);
            body.extend_from_slice(data);
            central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes()); // 作った版
            common(&mut central);
            central.extend_from_slice(&[0; 6]); // コメント長・ディスク番号・内部属性
            central.extend_from_slice(&0u32.to_le_bytes()); // 外部属性
            central.extend_from_slice(&offset.to_le_bytes());
            central.extend_from_slice(name);
        }
        let mut bytes = body.clone();
        bytes.extend_from_slice(&central);
        bytes.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        bytes.extend_from_slice(&[0; 4]);
        bytes.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&(entries.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&(central.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&(body.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&0u16.to_le_bytes());
        fs::write(&archive, bytes).unwrap();

        let listing = list_images(&archive, false).unwrap();
        assert_eq!(listing.images, ["第一話_001.jpg", "漫画_002.jpg"]);
        let mut reader = SourceReader::open(SourceMode::Zip, &archive);
        assert_eq!(reader.read("第一話_001.jpg").as_deref(), Some(&b"one"[..]));
        assert_eq!(reader.read("漫画_002.jpg").as_deref(), Some(&b"two"[..]));
        assert_eq!(reader.read("missing.jpg"), None);
    }

    #[test]
    fn missing_zip_cannot_be_listed() {
        let dir = TempDir::new();
        assert!(list_images(&dir.0.join("missing.zip"), false).is_none());
    }

    #[test]
    fn opening_an_image_lists_its_folder_and_starts_there() {
        let dir = TempDir::new();
        for name in ["a.png", "b.webp", "c.txt"] {
            fs::write(dir.0.join(name), name).unwrap();
        }
        fs::create_dir(dir.0.join("nested.png")).unwrap();

        let opened = dir.0.join("b.webp");
        let listing = list_images(&opened, false).unwrap();
        assert!(listing.mode == SourceMode::Folder);
        assert_eq!(listing.root, dir.0);
        let mut images = listing.images.clone();
        images.sort();
        let expected: Vec<String> = ["a.png", "b.webp"]
            .iter()
            .map(|n| dir.0.join(n).to_string_lossy().to_string())
            .collect();
        assert_eq!(images, expected);
        assert_eq!(listing.start_at, Some(opened.to_string_lossy().to_string()));

        let mut reader = SourceReader::open(SourceMode::Folder, &dir.0);
        assert_eq!(reader.read(&expected[0]).as_deref(), Some(&b"a.png"[..]));
    }

    #[test]
    fn subfolders_are_read_only_when_asked() {
        let dir = TempDir::new();
        for name in [
            "a.png",
            "._a.png",
            "vol1/b.png",
            "vol1/sub/c.png",
            ".hidden/d.png",
            "__MACOSX/vol1/._b.png",
        ] {
            let path = dir.0.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, name).unwrap();
        }
        fs::create_dir(dir.0.join("empty")).unwrap();
        let names = |include| {
            let mut images: Vec<String> = list_images(&dir.0, include)
                .unwrap()
                .images
                .iter()
                .map(|p| {
                    // 区切りは OS によって違う（Windows は "\\"）ので、"/" にそろえて比べる
                    Path::new(p)
                        .strip_prefix(&dir.0)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/")
                })
                .collect();
            images.sort();
            images
        };
        assert_eq!(names(false), ["a.png"]);
        // 隠しフォルダと Mac の付随データは読まない
        assert_eq!(names(true), ["a.png", "vol1/b.png", "vol1/sub/c.png"]);

        assert!(has_image_subfolders(&dir.0));
        assert!(!has_image_subfolders(&dir.0.join("vol1/sub")));
        // 画像の無いサブフォルダや隠しフォルダだけなら、サブフォルダは無いのと同じ
        fs::remove_dir_all(dir.0.join("vol1")).unwrap();
        assert!(!has_image_subfolders(&dir.0));

        assert_eq!(book_folder(&dir.0), Some(dir.0.clone()));
        assert_eq!(book_folder(&dir.0.join("a.png")), Some(dir.0.clone()));
        assert_eq!(book_folder(&dir.0.join("book.zip")), None);
    }
}
