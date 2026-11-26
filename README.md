# Ruby Translation Reader

ローカル AI（オンデバイス推論）を用いて、英文の難しい単語に日本語のルビを振り、必要に応じて文全体の行間訳も差し込む **デスクトップ（Windows）＆ Android 対応の英語リーダーアプリ** です。

外部 API へテキストを送信せず、端末上の **SQLite 辞書 ＋ Laya 難易度/多義語判定モデル (ONNX) ＋ PLaMo 3 Translate 0.8B (GGUF)** の 3 段階ハイブリッドパイプラインで動作します。

---

## 主な機能

- **0ms 先行ルビ描画＆段階的ストリーミング表示**
  - Stage 1（ローカル辞書・英語イディオム）を先に描画し、Laya / PLaMo の推論結果をビューポート優先で逐次反映します。
- **速度モード切替 (`Fast` / `Balanced` / `Accurate`)**
  - Android デフォルトは `Fast`、デスクトップデフォルトは `Balanced`。設定画面からいつでも切り替え可能です。
  - 真性多義語フィルタ (`is_core_polysemous`)・同一段落内の見出し語重複排除・Prefix KV-Cache 再利用・ONNX `.opt.onnx` キャッシュによる高速推論を実装しています。
- **ルビ密度 ＆ 文翻訳密度のリアルタイム調整（0ms）**
  - CEFR レベル（A1〜C2）や「ルビ密度」「文翻訳密度」スライダーを動かすだけで、再推論なしに即座に表示語・表示文をフィルタリングできます。
- **インタラクティブ学習機能**
  - ルビや単語をタップして「知っている（既知語登録）」・「文脈に合わせて再翻訳」・任意の文のオンデマンド和訳が可能です。
- **Android 対応**
  - 他アプリからのテキスト共有（Share Intent / `SEND` インテント）、ファイルピッカー（`content://` URI 対応の `.txt` / `.md` 読み込み）、アプリ内モデルダウンローダーを備えています。

---

## リポジトリ構成

```text
.
├── apps/tauri-app/         # Tauri v2 + React フロントエンド / Android プロジェクト
├── crates/
│   ├── ruby-core/          # パイプライン制御・CEFR 難易度・重複排除・Streaming イベント
│   ├── ruby-decision/      # Laya (ONNX Runtime) 判定エンジン・マイクロバッチ推論
│   ├── ruby-translate/     # PLaMo 3 Translate (llama-cpp-2) 推論・PFML3 プロンプト・KV-Cache
│   ├── ruby-storage/       # SQLite 辞書・既知語・翻訳キャッシュ永続化
│   └── ruby-poc-cli/       # ベンチマーク / Laya パリティ検証 / HTML デモ生成 CLI
├── scripts/                # ビルド補助スクリプト・辞書ビルドスクリプト
└── docs/                   # Android ビルド手順・ベンチマーク実測結果
```

---

## セットアップ ＆ ビルド手順

大容量のモデルファイル・ビルド成果物・外部ツールチェーンは `.gitignore` で除外しています。

### 1. 依存ツール (`llama-cpp-rs`) の配置

`Cargo.toml` はローカルの `.tools/llama-cpp-rs`（`utilityai/llama-cpp-rs` commit `feebf11` / `v0.1.162` 相当）を参照します。サブモジュール込みでチェックアウトしてください：

```bash
git clone --recursive https://github.com/utilityai/llama-cpp-rs.git .tools/llama-cpp-rs
git -C .tools/llama-cpp-rs checkout feebf11
git -C .tools/llama-cpp-rs submodule update --init --recursive
```

### 2. ローカル辞書データベース (`en_ja_base.sqlite`) の用意

`assets/en_ja_base.sqlite` を配置します（`scripts/build_dict_db.py` で元データからビルド可能）。Android 実機ビルドに含める場合は、同じファイルを以下にコピーしてください：

- デスクトップ用: `assets/en_ja_base.sqlite`
- Android アセット用: `apps/tauri-app/src-tauri/gen/android/app/src/main/assets/en_ja_base.sqlite`

### 3. AI モデルの準備

アプリ起動後、右上の **「設定 ＞ モデル管理」** から Laya (ONNX INT4) と PLaMo 3 Translate 0.8B (GGUF Q4_K_M) をアプリ内ダウンロードできます。CLI でローカル検証する場合は `models/` 配下に配置してください。

### 4. デスクトップ (Windows) の起動・ビルド

```bash
# フロントエンド依存インストール
npm --prefix apps/tauri-app install

# 開発モード起動
npm --prefix apps/tauri-app run tauri dev

# リリースビルド (--no-bundle)
npm --prefix apps/tauri-app run tauri build -- --no-bundle
```

*(Windows 環境で Visual Studio Build Tools / CMake / Ninja / `LIBCLANG_PATH` を自動設定する場合は `scripts/run_tauri.cmd` 経由で実行されます。)*

### 5. Android APK ビルド

Android ビルドの詳細（NDK / `GGML_CPU_ARM_ARCH=armv8.2-a+dotprod+fp16` / `libonnxruntime.so` 配置など）は [docs/android-guide.md](docs/android-guide.md) を参照してください。

```cmd
scripts\run_tauri_android.cmd build --apk --target aarch64
scripts\build_android_apk.cmd
```

---

## ドキュメント

- [docs/android-guide.md](docs/android-guide.md) — Android ビルド・実機テスト手順
- [docs/poc-benchmark.md](docs/poc-benchmark.md) — Phase 0〜高速化チューニングまでの実測ベンチマーク

## ライセンス

[MIT License](LICENSE)
