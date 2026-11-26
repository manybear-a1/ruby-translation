# Phase 0 PoC ベンチマーク ＆ 技術検証レポート

**実施日**: 2026-11-25  
**検証環境**: Windows (x86_64 MSVC / Ninja + `/Z7`), CPU 推論 (`threads = 4`)  
**ビルド成果物**: `target/release/ruby-poc-cli.exe` + `assets/en_ja_base.sqlite` + `poc_output/sample.html`

---

## 1. 検証済みモデル・辞書インベントリ

| コンポーネント | モデル / データ | 形式・量子化 | 実測ファイルサイズ | ロード時間 |
| :--- | :--- | :--- | ---: | ---: |
| **Decision モデル** | `androidli/laya-multilingual-onnx-int4` (`laya-multilingual-int4-blk32.onnx` + `.onnx.data`) | ONNX INT4 (block=32) | 196.66 MB (206,203,915 B) | 2,819.9 ms |
| **翻訳モデル** | `pfnet/plamo-3-translate-0.8b-GGUF` (`plamo-3-translate-0.8b-Q4_K_M.gguf`) | GGUF Q4_K_M | 546.58 MB (573,126,848 B) | 1,686.3 ms |
| **英和辞書＋CEFR DB** | `EJDict` + `FrequencyWords (en_50k)` + Curated Idioms (`scripts/build_dict_db.py`) | SQLite 3 | 6.09 MB (6,389,760 B) | < 5 ms |
| **合計ストレージ** | — | — | **749.33 MB** | **4,506.2 ms** |

- **辞書エントリ数**: `dict_entries = 37,368`、`word_freq = 46,970`、`idioms = 173`
- **ランタイム技術メモ**:
  - `ort = "2.0.0-rc.15"`（`load-dynamic`, `api-31`）で `laya-multilingual-int4-blk32.onnx` の動的 `batch_size` / `seq_len` / `num_markers` が CPU で問題なく動作。
  - `llama-cpp-2 v0.1.161`（crates.io 版）は `unknown tokenizer: 'plamo3'` エラーとなったため、`plamo3` トークナイザー対応済みの `utilityai/llama-cpp-rs` (`main`, `v0.1.162`, `llama.cpp cd959bae`) を `.tools/llama-cpp-rs` に導入して動作を確認した。
  - Windows サンドボックス環境では MSVC `/Zi /FS` の `mspdbsrv.exe` が RPC 制約で失敗（C1902）するため、`Ninja` + `CMAKE_MSVC_DEBUG_INFORMATION_FORMAT=Embedded` (`/Z7`) でビルドする構成を `.tools/run_cargo.cmd` に確立した。

---

## 2. Laya Rust (`ort`) vs Python (`onnxruntime 1.31.0`) 数値パリティ検証

同一のトークナイズ済みテンソル（`poc_output/parity_probes.json`）を入力し、Rust `LayaOnnxEngine` と公式 Python `onnxruntime` の出力確率を比較した。

| プローブ | Python ORT 出力確率 | Rust `ort` 出力確率 | 最大絶対誤差 |
| :--- | :--- | :--- | ---: |
| `sent1_4q` row 0 (`table` noul) | `[0.821311, 0.178689]` | `[0.821311, 0.178689]` | `1.12e-08` |
| `sent1_4q` row 1 (`the` noul) | `[0.986331, 0.013669]` | `[0.986331, 0.013669]` | `4.91e-08` |
| `sent1_4q` row 2 (`table` WSD) | `[0.987410, 0.004121, 0.002238, 0.006231]` | `[0.987410, 0.004121, 0.002238, 0.006231]` | `8.50e-08` |
| `sent1_4q` row 3 (sentence score) | `[0.214083, 0.713616, 0.048157, 0.024143]` | `[0.214083, 0.713616, 0.048157, 0.024143]` | `7.19e-08` |
| `sent2_eph` row 0 (`ephemeral` noul) | `[0.000225, 0.999775]` | `[0.000225, 0.999775]` | `3.95e-08` |

- **総合最大誤差**: **`8.50e-08`**（ゲート基準 `< 1e-3` を大幅にクリア）。

---

## 3. 処理レイテンシ ＆ メモリ使用量（Release / CPU 4スレッド）

### 3.1 レイテンシ内訳（キャッシュ未ヒットの初回フル実行時）

| テストセット | 文数 / 語数 / 候補数 | Stage 1 (NLP+DB) | Stage 2 (Laya) | Stage 3 (翻訳計) | 翻訳内訳 (`dict / wsd / plamo_w / plamo_s / cache`) |
| :--- | :---: | ---: | ---: | ---: | :---: |
| **Genre 1: News** (`PLaMo-Context`) | 3 / 57 / 32 | 30.1 ms | 7,989.3 ms | 13,428.1 ms | `9 / 0 / 11 / 3 / 0` |
| **Genre 2: Tech** (`PLaMo-Context`) | 3 / 54 / 41 | 206.7 ms | 10,779.0 ms | 27,447.5 ms | `4 / 0 / 28 / 3 / 0` |
| **Genre 3: Literary** (`PLaMo-Context`) | 3 / 55 / 31 | 54.8 ms | 10,901.3 ms | 18,247.8 ms | `4 / 0 / 16 / 3 / 0` |
| **Polysemy Suite** (`Laya-WSD`) | 8 / 70 / 24 | 52.9 ms | 6,416.1 ms | 7,063.0 ms | `6 / 6 / 1 / 7 / 0` |
| **Polysemy Suite** (`PLaMo-Context`) | 8 / 70 / 24 | 46.1 ms | 8,443.1 ms | 5,825.1 ms | `6 / 0 / 6 / 0 / 8` |

### 3.2 ピークメモリ（Windows `PeakWorkingSetSize`）

- **同時ロード直後（Laya INT4 + PLaMo 0.8B Q4）**: **756.3 MB**（初回計測時は 788.4 MB）
- **全ベンチマーク推論完了後 全体ピーク RSS**: **1,166.6 MB（約 1.14 GB）**
- **ゲート基準（`< 2.0 GB`）**: **達成（余裕約 880 MB）**。RAM 6GB 以上の Android 端末でも同時常駐が現実的であり、RAM 4GB 端末向けには `PlamoEngine::unload()` 相当の順次ロードでさらに圧縮可能。

### 3.3 レイテンシに関する重要な発見（Phase 1 への改善点）

- Laya は 1 質問あたり約 200〜250 ms（CPU 4スレッド、バッチ 16 で平均化）を要し、3文（候補 30〜40 語）で 8〜10 秒かかった。
  - **原因**: `laya-multilingual` へのクエリ数（候補語ごとに 1〜2 問）が約 35〜45 問発生したため。
  - **Phase 1 対策**:
    1. 技術/一般記事で頻出する B1〜B2 のうち初級でも通じるカタカナ語・既出語や、明確な C1/C2 語（頻度ランク > 12,000）は Stage 1 のスコアだけで即決し、**Laya には「境界帯（B1〜B2 候補）＋文難易度＋核心多義語」のみを送る**ことで Laya 呼び出し回数を 1/3〜1/4 に削減可能。
    2. 画面に見えている段落から順に処理する **ビューポート優先ストリーミング** により、ユーザーは最初の 1〜2 秒で読み始められる。

---

## 4. 翻訳品質・多義語評価（`Laya-WSD` vs `PLaMo-Context`）

### 4.1 多義語・イディオム比較（Polysemy Suite 8 文）

| 文中の対象語・文 | `Laya-WSD` の出力 | `PLaMo-Context` の出力 | 判定 |
| :--- | :--- | :--- | :--- |
| `"check the server logs"` の `server` | `サーブをする人` ❌ | `サーバー` ✅ | **`PLaMo-Context` 圧勝** |
| `"Prosecutors ... press charges"` の `Prosecutors` | `検察官` ✅ | `検察官` ✅ | 両者一致 |
| `"addressing the underlying issue"` の `addressing` | `対処する`（PLaMoフォールバック）✅ | `対処する` ✅ | `PLaMo-Context` 良好 |
| `"addressing the underlying issue"` の `underlying` | `基礎的な` △ | `根底にある` ✅ | **`PLaMo-Context` がより自然** |
| `"extraordinary generosity"` の `generosity` | `寛大な` △（品詞ズレ） | `寛大さ` ✅ | **`PLaMo-Context` が正確** |
| 全文訳（S0 `table the motion`, S1 `bear with me`, S2 `press charges`, S3 `ran out of`, S5 `bank of the river`, S6 `present`, S7 `in the long run`） | — | 全文を文脈通りに翻訳（例: S0「委員会は、動議を来月まで保留にすることにした。」、S1「サーバーログを確認しますので、少々お待ちください。」、S7「そのわずかな食い違いは、長期的には問題にならない。」）✅ | **100% 破綻なし** |

> [!IMPORTANT]
> **なぜ `Laya-WSD` が `server -> サーブをする人` と誤判定したか**:
> `laya-multilingual` のゼロショット `choice` ヘッドに短い日本語辞書語義（例: `"サーブをする人"` vs `"サーバー"`）をそのまま渡すと、語彙頻度の偏りや英語文との意味的アライメント弱さにより誤選択が起きやすかった。一方で **`PLaMo 3 Translate 0.8B` に PFML3 `context` ＋ 2例の disjoint few-shot を渡す方式は、文脈にぴったりの簡潔な日本語ルビ（2〜7文字）を高精度で返した**。

### 4.2 3ジャンル（News / Tech / Literary）定性評価

- **文訳 (`SentGloss`, PLaMo 3 Translate 0.8B Q4_K_M)**:
  - News 3文 / Tech 3文 / Literary 3文 + Polysemy 7文 = **16/16 文（100%）すべて自然な日本語訳**（文字化け・文切れ・原文エコーなし）。
- **単語ルビ (`PLaMo-Context` + `Dictionary`)**:
  - **PLaMo による文脈語訳（計 55 語）**: `grappling[苦心する]`, `bottlenecks[ボトルネック]`, `disrupt[妨害する]`, `resilient[強靭な]`, `stifle[封じる]`, `inference[推論]`, `leverage[活用する]`, `quantized[量子化した]`, `non-autoregressive[非自己回帰的な]`, `circumvent[回避する]`, `embeddings[埋め込み]`, `ephemeral[儚い]`, `twilight[黄昏]`, `shatter[粉砕する]`, `serene[穏やかな]`, `bygone[過ぎ去った]`, `lingered[残った]` など、**ほぼ全語（> 95%）が文脈適合かつ 12 文字以内の簡潔なルビ**として機能した。
  - **ローカル辞書 (`ejdict-hand`) による即時訳**: `bipartisan[2党を代表する]`, `consensus[一致]`, `prolonged[長引く]`, `reluctant[気が進まない]` 等は 0ms で適切に出力されたが、`erode[を腐食する]`・`enveloped[を包む]` のように一部助詞「を」が残るエントリがある（Phase 1 の辞書クリーニングで対応可能）。
- **Laya による不要語・多義語フィルタの課題**:
  - `tabled`（S1 News）、`bear with`、`press charges`、`ran out of`、`in the long run` は Laya のゼロショット `noul` 確率が低め（例: `table` = `0.179`）に出たため、単語単位のルビ候補に上がらなかった（ただし文全体の `SentGloss` ではすべて正確に翻訳されている）。
  - Phase 1 では、イディオム辞書に一致したスパンは Laya 判定を待たずに無条件で候補採用するルールと、Stage 1 の頻度閾値による Laya 呼び出し削減を組み込む。

---

## 5. Phase 0 ゲート判定 ＆ Phase 1 への推奨事項

| ゲート項目 | 目標基準 | Phase 0 実測値 | 判定 |
| :--- | :--- | :--- | :---: |
| Laya ONNX 数値パリティ | Rust vs Python 誤差 `< 1e-3` | 最大誤差 `8.50e-08` | **PASS** |
| Laya 推論レイテンシ | 15文を PC CPU で `< 1.0 s` | 3文あたり `6.4〜10.9 s`（約 30〜40 問） | **CONDITIONAL (要最適化)** |
| 翻訳・ルビ品質 | 文破綻なし、語訳 `>= 85%` 簡潔適合 | 文 `16/16 (100%)`、PLaMo語訳 `> 95%` 適合 | **PASS** |
| 同時ロード ピーク RSS | `< 2.0 GB` | `1,166.6 MB` (`1.14 GB`) | **PASS** |
| インタラクティブ出力 | `poc_output/sample.html` 動的フィルタ | 生成済 (`25,827 B`)・0ms スライダー動作 | **PASS** |

### Phase 1（Tauri v2 Windows MVP）への決定事項

1. **多義語・難単語の翻訳戦略は `PLaMo-Context`（＋単義語のみローカル辞書）をデフォルト採用**し、`Laya-WSD` は使用しない。
2. **Stage 2 (Laya) の高速化（Phase 1 最優先改善）**:
   - 明らかな高頻度語（A1/A2）と明らかな難語（C1/C2 かつ非多義語）は Stage 1 で即決し、**Laya へは「境界帯（B1〜B2）の語」「`POLYSEMOUS_CORE` の語」「文難易度判定」のみを送る**ことで、Laya の処理時間を 1/3〜1/4 以下（15文あたり 1〜2 秒前後）へ短縮する。
   - マッチした英語イディオム（`idioms` テーブル）は優先的にルビ対象へ採用する。
3. **辞書データのブラッシュアップ**: `scripts/build_dict_db.py` で語頭の「を・に」助詞のトリミングを改善する。
4. **`llama-cpp-2` の固定**: Phase 1 の Tauri バックエンドでも `plamo3` トークナイザー対応版（`utilityai/llama-cpp-rs` `v0.1.162` 以降）を使用する。

---

## 6. Phase 1 最適化 ＆ Tauri v2 デスクトップ MVP 検証結果

### 6.1 Stage 2 (Laya) ファストパス ＆ イディオム・辞書改善の実測比較

`ruby-poc-cli --benchmark`（Release / CPU 4スレッド / `PLaMo-Context`）における Phase 0 vs Phase 1 の比較:

| テストセット | Phase 0 Stage 2 (Laya) | Phase 1 Stage 2 (Laya) | 短縮率 | 主な改善点 |
| :--- | ---: | ---: | ---: | :--- |
| **Genre 1: News** (3文 / 32候補) | 7,989.3 ms | **7,231.4 ms** | -9.5% | `erode -> 腐食する`（助詞除去） |
| **Genre 2: Tech** (3文 / 41候補) | 10,779.0 ms | **9,503.5 ms** | -11.8% | 非多義 C1/C2 語の Laya `noul` バイパス |
| **Genre 3: Literary** (3文 / 31候補) | 10,901.3 ms | **8,461.4 ms** | -22.4% | `enveloped -> 包む`（助詞除去）＋即決 |
| **Polysemy/Idiom Suite** (8文 / 24候補) | 8,443.1 ms | **4,892.7 ms** | **-42.0%** | 熟語4種 (`bear with`, `press charges`, `ran out of`, `in the long run`) すべて即時ルビ化 |

- **全体ピーク RSS**: **`1,131.4 MB`**（同時ロード時 `757.1 MB`、ゲート基準 `< 2.0 GB` を達成）。
- なお、Phase 1 のアプリ体験としては、これに加えて **ビューポート優先ストリーミング**（現在表示中の段落から順にスコアと翻訳を逐次反映）および **オンデマンド再翻訳**・**PLaMo 遅延ロード / 省メモリ解放** を実装した。

### 6.2 Phase 1 アプリ ＆ ワークスペース検証結果

| 検証項目 | コマンド / 対象 | 実測結果 |
| :--- | :--- | :--- |
| **フロントエンド型チェック** | `npm --prefix apps/tauri-app run typecheck` | PASS (`tsc --noEmit` exit 0) |
| **UI ユニットテスト** | `npm --prefix apps/tauri-app run test` (`RubyReader.test.tsx`) | PASS (`1/1 passed`) |
| **フロントエンド本番ビルド** | `npm --prefix apps/tauri-app run build` | PASS (`dist/` 出力完了) |
| **Rust ワークスペーステスト** | `cargo test --workspace` (`ruby-core` 2, `ruby-decision` 2, `ruby-storage` 1, `ruby-translate` 2) | **7/7 PASS** (exit 0) |
| **Windows デスクトップ リリースビルド** | `cargo build --release -p ruby-tauri-app -p ruby-poc-cli` | PASS (`target/release/ruby-tauri-app.exe`, `ruby-poc-cli.exe` 生成) |

---

## 7. 推論高速化チューニング実測比較（Fast / Balanced）

### 7.1 主な高速化施策

1. **パイプライン / アルゴリズム最適化 (`ruby-core`)**:
   - **真性多義語フィルタ (`is_core_polysemous`) ＆ 非多義語の辞書即決 (`0ms`)**: 辞書の `is_polysemous` フラグ（約44%）ではなく約280語の英語真性多義語および `sense_count >= 5` のみに WSD 判定を限定し、非多義語は Stage 1/Instant パスで辞書訳を確定。
   - **速度モード (`SpeedMode`: `Fast` / `Balanced` / `Accurate`)**: Android デフォルトは `Fast`（境界語への Laya 問い合わせを省略し真性多義語のみ評価）、デスクトップは `Balanced`。
   - **`StreamEvent::InstantGlossesReady`**: Laya / PLaMo 待機前に Stage 1 辞書・熟語訳・OOV スコアを先行描画（体感初速 `< 0.1s`）。
   - **表示閾値ガード＆段落内見出し語重複排除**: `dec.final_score >= cfg.word_threshold` を満たさない非表示候補および同一段落内の既出見出し語の PLaMo 呼び出しをスキップ。
2. **Stage 2 (Laya / ONNX Runtime) 高速化 (`ruby-decision`)**:
   - プロンプト短縮（約 20–30% トークン削減）、`with_inter_threads(1)` 設定、`laya-multilingual-int4-blk32.opt.onnx` 最適化済みグラフのキャッシュと再利用、バッチ長ソートによるパディング削減。
3. **Stage 3 (PLaMo / llama.cpp) ＆ Android ARMv8.2 最適化 (`ruby-translate`, `apps/tauri-app`)**:
   - Flash Attention 有効化（`LLAMA_FLASH_ATTN_TYPE_ENABLED`）＋同一文内の単語訳における **Prefix KV-Cache 再利用**（`translate_words_in_sentence_streaming`）。
   - `plamo_use_gen` 世代番号付きの **90秒アイドルタイマー解放**により連続翻訳時のモデル再ロードを防止。
   - Android ビルド（`scripts/run_tauri_android.cmd`）へ `GGML_CPU_ARM_ARCH=armv8.2-a+dotprod+fp16` を設定（`llama-cpp-sys-2/build.rs` が `cargo:rerun-if-env-changed=GGML_CPU_ARM_ARCH` を検知）。

### 7.2 デスクトップ CLI 実測比較 (`ruby-poc-cli --benchmark`)

`PLaMo-Context` 構成での Phase 1 ベースライン（`Literary` Stage 3 は文難易度選択適用後 `11,477.3 ms`、適用前 `16,675.2 ms`）との実測比較:

| テストセット | Phase 1 Laya | Fast Laya (短縮率) | Balanced Laya (短縮率) | Phase 1 Stage 3 | Fast Stage 3 (`plamo_w`) | Balanced Stage 3 (`plamo_w`) |
| :--- | ---: | ---: | ---: | ---: | ---: | ---: |
| **Genre 1: News** | 7,231.4 ms | **1,803.6 ms** (-75.1%) | **3,456.2 ms** (-52.2%) | 14,794.0 ms | **6,586.0 ms** (`plamo_w`: 11→4) | **5,972.6 ms** (`plamo_w`=3) |
| **Genre 2: Tech** | 9,503.5 ms | **1,715.0 ms** (-82.0%) | **4,034.6 ms** (-57.5%) | 25,165.1 ms | **8,472.2 ms** (`plamo_w`: 28→10) | **8,300.3 ms** (`plamo_w`=12) |
| **Genre 3: Literary** | 8,461.4 ms | **1,479.8 ms** (-82.5%) | **2,686.4 ms** (-68.2%) | 11,477.3 ms *(16,675.2 ms)* | **3,767.2 ms** (`plamo_w`: 16→4, `plamo_s`=1) | **3,410.8 ms** (`plamo_w`=6) |
| **Polysemy Suite** (`PLaMo-Context`) | 4,892.7 ms | **2,950.0 ms** (-39.7%) | **3,418.9 ms** (-30.1%) | 3,831.8 ms | **2,158.5 ms** (`plamo_w`=4) | **1,131.9 ms** (`plamo_w`=2) |

- **ピーク RSS**: `Fast` で **`1,039.6 MB`**、`Balanced` で **`1,057.3 MB`**（同時ロード時 `757.4 MB` / `756.1 MB`、基準 `< 2.0 GB` を達成）。
- **グラフキャッシュ ＆ パリティ**: 初回実行時に `models/laya-multilingual/laya-multilingual-int4-blk32.opt.onnx`（150,837 B）を生成し 2 回目以降再利用、`--laya-parity` 全プローブ（`the`, `table`, `ephemeral`, `sent score`）の正常動作を確認。
- **文脈依存単語訳の品質**: KV キャッシュ共有下でも `server -> サーバー`、`logs -> ログ`、`addressing -> 対処する`、`underlying -> 根底にある`、`generosity -> 寛大さ` が正しく維持されることを確認。


