[English](#english)

# MangaReeda

Linux と Windows で動く、オフラインのマンガ・コミックビューアです。Rust で書かれています。Mac では検証していませんが環境を整えればビルドや移植ができる可能性は高いです。

見開き表示、書庫を展開せずに読む、キー・マウス・ゲームパッドでの操作などができます。

かつての人気ソフト「マンガミーヤ」（MangaMeeya）にインスパイアされて作りました。マンガミーヤのコードは含まず、マンガミーヤの作者とも関係ありません。

プラグイン形式で Dropbox、Google Drive などのクラウドと連携できるほか、ブックリストのファイル名インクリメンタル検索、ファイル内の OCR 透明テキストを利用した本文検索、透明テキストのない PDF に対しては OCR エンジンを利用して独自にテキスト生成、所有しているファイルの全文検索、など、今日的な機能を多数搭載しました。

Localized in Japanese and English.

## 更新情報

### 2026.12.0

#### 機能追加
- Kindle で読んだ本を履歴に出すようにしました。履歴のタブ、ツールバーの履歴メニュー、メニューバーの最近の本に、手元の本と混ぜて開いた順に並びます。別のアカウントで読んだ本は出ません
- Kindle のテキストの本（小説など）を読めるようにしました。Aa ボタンなどのクリックが、ページ送りにならなくなります
- Kindle で本を開いているとき、Ctrl +/−/0 で拡大・縮小するのを読んでいるページだけにしました（それまでは本棚も含め画面全体が拡大されていました）
- タッチ画面で、本棚のタップとダブルタップが効くようにしました

#### 修正
- Mac で作った ZIP の `__MACOSX` フォルダの中身をページとして扱っていたため、開いても何も表示されないことがあったのを直しました
- ZIP の中のファイル名が文字化けすることがあったのを直しました（Mac の古い圧縮機能や、日本語版 Windows で作った ZIP）
- Windows で、履歴やブックリストの場所が `\\?\C:\…` のように表示されていたのを直しました
- 窓の幅が狭いとき、本棚の右端の案内がタブに重なっていたのを直しました

### 2026.11.0

#### 機能追加
- Kindle Cloud Reader のプラグインを同梱しました。Amazon のアカウントと、Google Chrome 系のブラウザ（Windows は標準の Edge でも可。ほか Chromium 系の派生ブラウザなど）が要ります。本をダウンロードするツールではありません。ソフトの中でブラウザを動かして Cloud Reader を映すだけなので、できることには限りがあります（[docs/plugins.md](docs/plugins.md#kindle)）
- OCR のプラグインに RapidOCR を追加しました。本体には同梱されていませんので別途ダウンロードしてください。さほど精度は高くありませんのでチューンして使うといいかもしれません。導入方法はアーカイブ内の README を参照（[plugins/rapidocr](plugins/rapidocr/README.md)）
- キーの割り当てを「未割り当て」に戻せるようにし、操作「閉じる」を追加しました
- 本を別の場所へ移動・コピーしても、OCR の結果を引き継ぐようにしました

#### 修正
- 「奇数ページ開始」の設定が、次の起動で戻っていたのを直しました
- 単ページ表示から奇数ページ開始へ切り替えると、読んでいた位置がずれたのを直しました
- 設定画面を整理しました（プラグインを「クラウド」と「OCR」に分けた、スライダーのはみ出しなど）
- manga-ocr のプラグインの入れ方を直しました（入れ替えに失敗したときは前のものに戻す、など）

## 主な機能

- 単ページ、見開き（右から左／左から右）、縦スクロール（Web マンガ）表示
- 縦長のページが続くと見開きにする自動見開き、1枚目の前に白紙を入れる奇数ページ開始
- 横長のページを左右に分けて半分ずつ見せる自動単ページ表示
- ページのサムネイル一覧と、同じフォルダの冊を表紙で並べる表紙サムネイル
- 冊ごとに読んでいた位置を覚えるしおりと履歴
- 履歴とお気に入りを表紙で並べるブックリスト（表紙サムネイルの画面で Tab で切り替え）
- プラグインで本の一覧を足せるブックリスト。Dropbox、Google Drive、Kindle（Cloud Reader を窓の中で読む）についてはプラグイン同梱。BOOKSCAN の本棚表示ができるプラグインも試作（[docs/plugins.md](docs/plugins.md)）
- 本の本文を検索（Ctrl+F）。PDF に埋め込まれた透明テキストが対象。埋め込みテキストのない本は OCR のプラグインで読んでから探す（Windows は OS 標準搭載の高性能な OCR を使います。Linux は Tesseract のプラグインを同梱）。マンガ向けには [manga-ocr のプラグイン](plugins/manga-ocr/README.md)も試作しました。軽く動く [RapidOCR のプラグイン](plugins/rapidocr/README.md)もあります
- ファイルを横断した全文検索（Shift+Ctrl+F）。ファイル名については履歴・お気に入り・ダウンロード済みファイル、およびユーザーが設定したフォルダが対象。本文については、一度でも開いたことのある PDF（ソフト上でいま開いている本や、ソフトがアイドル状態の際にバックグラウンドで処理した本。最大 1000 冊）内の文字列と、独自の OCR 機能の結果を対象にできます。
- ルーペ、表示の縮小拡大、およびそのフィルタ（最近傍、線形補間、Catmull-Rom、Lanczos3）
- 書庫を展開せずに直接読む。サブフォルダの画像も読める
- 同じフォルダの前後の冊、隣のフォルダへの移動
- キーボード・マウス（クリック、ダブルクリック、長押し、ボタンの同時押し）・ゲームパッドの割り当てを自由に変えられる。マンガミーヤ風の割り当ても選べる
- 動く WebP、GIF、APNG の再生や自動ページ送り

## その他の特筆すべき機能

- 表紙が表示されないファイルについては、メニューバーの「ブックリスト」から「このページを表紙にする」を選ぶと、表紙として使用できます。

## 対応形式

| 種類 | 形式 |
|---|---|
| 書庫 | `.zip` `.cbz` `.rar` `.cbr` |
| 文書 | `.pdf`（pdfium ライブラリが必要。下記参照） |
| フォルダ | フォルダ内の画像をそのまま読む |
| 画像 | `.png` `.jpg` `.jpeg` `.bmp` `.tiff` `.webp` `.avif` `.tga` `.gif` |

## リリース

ビルドしないひと用。[Releases](https://github.com/neatsorg/MangaReeda/releases) から、使用する OS のファイルをダウンロードして展開し、バイナリを実行すれば起動できます。

| ファイル | 中身 |
|---|---|
| `mangareeda-<版>-windows-x64.zip` | Windows 版。本体と、Dropbox・Google Drive・Kindle・OCR のプラグイン |
| `mangareeda-<版>-linux-x64.tar.gz` | Linux 版。同じく本体とプラグイン（PDF を開くための libpdfium.so も同梱） |
| `mangareeda-bookscan-<版>-<OS>-x64` | BOOKSCAN のプラグイン。使う人だけ、本体と同じフォルダに置く。変更の無い版では作らないので、Releases でいちばん新しいものを使う |
| `mangareeda-manga-ocr-<版>.tar.gz` | マンガ向けの OCR のプラグイン（Linux、GPL-3.0） |
| `mangareeda-rapidocr-<版>.tar.gz` / `.zip` | 軽い OCR のプラグイン（Linux・Windows。中身は同じ） |

- このソフトは署名をしていないので、Windows で初めて起動するときに SmartScreen の警告が出ることがあります。
- Linux では、展開したフォルダの `packaging/linux/install.sh` を実行すると、ランチャーにアイコン付きで出せます。OCR を使うには Tesseract が要ります（ビルドの節を参照）。

プラグインを使用するには各サービスのAPIキーや登録情報が必要です。詳しくは docs/plugins.md を参照してください。

## ビルド

ビルドには Rust のツールチェーン、C/C++ コンパイラ（RAR の展開に使う）、AVIF のデコードに使う dav1d が必要です。

```sh
# Arch Linux 系の例
sudo pacman -S --needed base-devel rust dav1d

cargo build --release --workspace
./target/release/mangareeda [開くファイルやフォルダ]
```

Windows では、Visual Studio（C++ のビルドツール）と [vcpkg](https://github.com/microsoft/vcpkg) で入れた dav1d を使います。`.cargo.win` を `.cargo` という名前で写すと、vcpkg の pkg-config を使うようになります。

```bat
rem vcpkg を C:\vcpkg に入れた例
C:\vcpkg\vcpkg install dav1d:x64-windows pkgconf:x64-windows
set VCPKG_ROOT=C:\vcpkg
xcopy /e /i .cargo.win .cargo
cargo build --release --workspace
```

ビルド時に `--workspace` を付けると、BOOKSCAN・Dropbox・Google Drive のプラグイン（`mangareeda-bookscan`、`mangareeda-dropbox`、`mangareeda-gdrive`）と、OCR のプラグイン（`mangareeda-ocr-tesseract`、Windows では `mangareeda-ocr-windows`）も同じフォルダにできます。要らなければ外してください。

Linux で OCR を使うには Tesseract と日本語のデータが要ります（Arch Linux 系では `sudo pacman -S tesseract tesseract-data-jpn tesseract-data-jpn_vert`）。Windows では、Windows の言語機能のインストールで日本語が追加されていれば使えるはずです。

Linux で PDF を開くには `libpdfium.so` が必要です。別途インストールしてください。実行ファイルと同じフォルダ、システムのライブラリの順に探します。Arch Linux 系の場合は、AUR の `pdfium-binaries-bin` を入れると `/usr/lib/libpdfium.so` に置かれ、そのまま使えます。ほかの Linux 環境では、[pdfium-binaries](https://github.com/bblanchon/pdfium-binaries/releases) の Linux 版を展開し、`lib/libpdfium.so` を実行ファイルと同じフォルダに置いてください。

Linux の Wayland 環境の場合、ランチャーや dock にアイコン付きで出すには、ビルドしたあとに次を実行する必要があるかもしれません。これはアプリケーション一覧（`~/.local/share/applications`）に `.desktop` ファイルとアイコンを入れるスクリプトです。外すときは `--uninstall` を付けて実行してください。

```sh
packaging/linux/install.sh            # target/release/mangareeda を登録する
packaging/linux/install.sh /path/to/mangareeda   # ほかの場所の実行ファイルを登録する
```

ソフトの設定は `~/.config/MangaReeda/settings.json`（`XDG_CONFIG_HOME` があるならその下）に保存されます。

## 注意事項

このソフトは閲覧するための道具です。

- マンガ、コミック、書庫などのコンテンツを提供・配布するためのものではなく、入手先へのリンクも持ちません。
- プラグインは、利用者自身が契約しているサービスに、利用者のアカウントで接続します。サービスの利用規約にしたがって使ってください。
- 開くコンテンツについては、利用者が責任を持ってください。
- Kindle のプラグインは、共用の PC で使うと他の人にもブラウザの閲覧内容を見られる可能性があります。現在のところ、これは仕様です。ご注意ください。
- 利用者が選んだコンテンツや入手先によって生じた著作権侵害その他の問題について、開発者は責任を負いません。

## ライセンス

Apache License 2.0（[LICENSE](LICENSE)）。
このソフトのベースにさせていただいたのは Lycoris52 氏の [RustMangaReader](https://github.com/Lycoris52/RustMangaReader) です。詳しくは [NOTICE](NOTICE) を参照してください。

同梱しているフォント（Noto Sans JP）は SIL Open Font License 1.1 です（[src/assets/OFL.txt](src/assets/OFL.txt)）。
Windows 用に同梱している `pdfium.dll` と `dav1d.dll` のライセンスは [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) を参照してください。

---

<a name="english"></a>

# MangaReeda (English)

An offline manga and comic viewer for Linux and Windows, written in Rust. It has not been tried on macOS, but with the right setup it is likely to build or port without much trouble.
It shows double-page spreads, reads archives without extracting them, and is controlled with the keyboard, mouse or a gamepad.

Inspired by MangaMeeya (マンガミーヤ), a once-popular Japanese viewer. It contains no MangaMeeya code and is not affiliated with MangaMeeya's author.

It brings many up-to-date features: links to cloud services such as Dropbox and Google Drive through plugins, incremental search of file names in the book list, searching the text of a book through its embedded OCR text layer, generating text with an OCR engine for PDFs without one, and full-text search across the files you own.

Localized in Japanese and English.

## What's new

### 2026.12.0

#### New
- Books read with the Kindle plugin are shown in the history: in the history tab, the toolbar's history menu and the recent books in the menu bar, mixed with local books in the order they were opened. Books read with another account are not listed
- Kindle text books (novels and the like) can be read. Clicks on the Aa button and similar controls no longer turn pages
- While a Kindle book is open, Ctrl +/-/0 zoom only the page being read (they used to zoom the whole window, the shelf included)
- Taps and double taps work on the shelf on touch screens

#### Fixes
- ZIP files made on a Mac could show nothing when opened, because the contents of their `__MACOSX` folder were taken as pages
- File names inside some ZIP files were garbled (ZIP files from older Mac archivers and from Japanese Windows)
- On Windows, places in the history and the book list read like `\\?\C:\...`
- On narrow windows, the hint at the right end of the shelf overlapped the tabs

### 2026.11.0

#### New
- A Kindle Cloud Reader plugin is now included. It needs an Amazon account and a Google Chrome-based browser (on Windows the built-in Edge works too, as do other Chromium-based browsers). It is not a tool for downloading books: it only runs a browser inside the app and shows Cloud Reader, so what it can do is limited ([docs/plugins.md](docs/plugins.md#kindle), in Japanese)
- A RapidOCR plugin for OCR. It is not bundled with the viewer, so download it separately. Its accuracy is not very high, so you may want to tune it. See the README in the archive to install it ([plugins/rapidocr](plugins/rapidocr/README.md), in Japanese)
- Key bindings can be set back to unassigned, and there is a new Close action
- OCR results are kept when a book is moved or copied to another place

#### Fixes
- The odd-page start setting went back to its old value on the next launch
- Switching from single page view to an odd-page start moved away from the page being read
- The settings window is tidied up (plugins grouped into Cloud and OCR, sliders no longer overflow, and more)
- Installing the manga-ocr plugin is more robust (the previous one is put back if replacing it fails, and more)

## Features

- Single page, double-page spread (right to left / left to right) and vertical scroll (web comic) views
- Automatic spreads for runs of portrait pages, and an odd-page start that puts a blank page before the first page
- Splitting wide pages into halves shown one at a time
- Page thumbnails, and cover thumbnails of the books in the same folder
- Per-book bookmarks and history
- A book list of history and favorites shown as covers (Tab switches lists in the cover thumbnails)
- Plugins that add book lists; plugins for Dropbox, Google Drive and Kindle (reading Cloud Reader inside the window) are included, and an experimental plugin shows the BOOKSCAN bookshelf ([docs/plugins.md](docs/plugins.md), in Japanese)
- Search the text of a book (Ctrl+F): the transparent text embedded in PDFs. Books without embedded text are read by an OCR plugin first (on Windows, the capable OCR built into the OS; on Linux, a Tesseract plugin is included). There is also an experimental [manga-ocr plugin](plugins/manga-ocr/README.md) for manga, and a lighter [RapidOCR plugin](plugins/rapidocr/README.md)
- Full-text search across files (Ctrl+Shift+F): file names from the history, favorites, downloaded files and folders you set; text from every PDF opened at least once (the book open now and books processed in the background while the app is idle, up to 1000) and from the results of the built-in OCR
- Loupe, zooming out and in, and their resampling filters (nearest, bilinear, Catmull-Rom, Lanczos3)
- Reads archives directly without extracting them, optionally including images in subfolders
- Moves to the previous / next book in the folder and to neighbouring folders
- Fully remappable keyboard, mouse (click, double click, long press, button chords) and gamepad controls, with a MangaMeeya-style preset
- Animated WebP, GIF and APNG playback, and automatic page turning

## Other notable features

- For a book whose cover is not shown, choose "Use This Page as the Cover" from the Book List menu to use the current page as its cover.

## Supported formats

| Kind | Formats |
|---|---|
| Archives | `.zip` `.cbz` `.rar` `.cbr` |
| Documents | `.pdf` (needs the pdfium library, see below) |
| Folders | images in the folder |
| Images | `.png` `.jpg` `.jpeg` `.bmp` `.tiff` `.webp` `.avif` `.tga` `.gif` |

## Releases

For those who do not build it themselves: download the file for your OS from [Releases](https://github.com/neatsorg/MangaReeda/releases), extract it and run the binary.

| File | Contents |
|---|---|
| `mangareeda-<version>-windows-x64.zip` | Windows build: the viewer and the Dropbox, Google Drive, Kindle and OCR plugins |
| `mangareeda-<version>-linux-x64.tar.gz` | Linux build: the same, with libpdfium.so for opening PDFs |
| `mangareeda-bookscan-<version>-<OS>-x64` | The BOOKSCAN plugin. Put it in the viewer's folder only if you use it. It is not rebuilt in versions that do not change it, so use the newest one in Releases |
| `mangareeda-manga-ocr-<version>.tar.gz` | An OCR plugin for manga (Linux, GPL-3.0) |
| `mangareeda-rapidocr-<version>.tar.gz` / `.zip` | A light OCR plugin (Linux and Windows; the same contents) |

- The programs are not signed, so SmartScreen may warn the first time you run them on Windows.
- On Linux, run `packaging/linux/install.sh` in the extracted folder to show the app with its icon in launchers. OCR needs Tesseract (see Build).

Plugins need an API key or account details for each service. See docs/plugins.md for details.

## Build

Building needs a Rust toolchain, a C/C++ compiler (for RAR support) and dav1d (for AVIF).

```sh
# Arch Linux and derivatives
sudo pacman -S --needed base-devel rust dav1d

cargo build --release --workspace
./target/release/mangareeda [file or folder to open]
```

On Windows, use Visual Studio (C++ build tools) and dav1d installed with [vcpkg](https://github.com/microsoft/vcpkg). Copying `.cargo.win` to `.cargo` makes the build use vcpkg's pkg-config.

```bat
rem with vcpkg in C:\vcpkg
C:\vcpkg\vcpkg install dav1d:x64-windows pkgconf:x64-windows
set VCPKG_ROOT=C:\vcpkg
xcopy /e /i .cargo.win .cargo
cargo build --release --workspace
```

Building with `--workspace` also builds the BOOKSCAN, Dropbox and Google Drive plugins (`mangareeda-bookscan`, `mangareeda-dropbox`, `mangareeda-gdrive`) and the OCR plugins (`mangareeda-ocr-tesseract`, and `mangareeda-ocr-windows` on Windows) next to the viewer. Leave it out if you do not need them.

OCR on Linux needs Tesseract with Japanese data (on Arch Linux and derivatives, `sudo pacman -S tesseract tesseract-data-jpn tesseract-data-jpn_vert`). On Windows, it should work once Japanese has been added through Windows' language features.

Opening PDFs on Linux needs `libpdfium.so`; install it separately. It is looked up next to the executable, then among the system libraries. On Arch Linux and derivatives, the AUR package `pdfium-binaries-bin` installs it as `/usr/lib/libpdfium.so`, which works as is. On other Linux systems, extract the Linux build from [pdfium-binaries](https://github.com/bblanchon/pdfium-binaries/releases) and put `lib/libpdfium.so` next to the executable.

On Linux with Wayland, you may need to run the following after building to show the app with its icon in launchers and docks. The script installs a `.desktop` file and the icon into your applications (`~/.local/share/applications`); run it with `--uninstall` to remove them.

```sh
packaging/linux/install.sh            # registers target/release/mangareeda
packaging/linux/install.sh /path/to/mangareeda   # registers an executable elsewhere
```

Settings are stored in `~/.config/MangaReeda/settings.json` (under `XDG_CONFIG_HOME` when set).

## Disclaimer

MangaReeda is a tool for viewing.

- It is not meant to provide or distribute manga, comics, archives or other content, and it has no links to download sources.
- Plugins connect to services the user subscribes to, with the user's own account. Follow each service's terms of use.
- Users are responsible for the content they open.
- If you use the Kindle plugin on a shared PC, other people may be able to see what the browser shows. This is how it works for now, so please be careful.
- The developers take no responsibility for copyright infringement or other issues arising from the content or sources users choose.

## License

Apache License 2.0 ([LICENSE](LICENSE)).
This software is based on [RustMangaReader](https://github.com/Lycoris52/RustMangaReader) by Lycoris52; see [NOTICE](NOTICE).

The bundled Noto Sans JP font is under the SIL Open Font License 1.1 ([src/assets/OFL.txt](src/assets/OFL.txt)).
For `pdfium.dll` and `dav1d.dll`, bundled for Windows, see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
