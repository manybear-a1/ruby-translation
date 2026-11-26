# Phase 2: Android ビルド ＆ 端末インストールガイド

## 1. アーキテクチャ・モバイル向け構成

- **ターゲット ABI**: `arm64-v8a` (`aarch64-linux-android`, API 28 / Android 9 以上)
- **オンデバイス推論エンジン**:
  - **Laya Decision**: `com.microsoft.onnxruntime:onnxruntime-android:1.31.1` (`libonnxruntime.so` を `ort` の `load-dynamic` でロード)
  - **PLaMo 3 Translate**: `llama-cpp-2 v0.1.162` + Android NDK `r27c` (`libc++_shared.so`)。Android では **Arm CPU 最適化済みの `plamo-3-translate-0.8b-Q4_0.gguf`（約 550 MB）** と **省メモリモード（推論後 `PlamoEngine::unload()`）** をデフォルト有効化。
- **辞書 DB (`assets/en_ja_base.sqlite`)**: APK 内アセットに同梱し、初回起動時に `MainActivity.onCreate()` がアプリの内部ストレージ（`filesDir/ruby_app.sqlite`）へ展開。
- **Android 他アプリ連携**: `AndroidManifest.xml` に `ACTION_SEND` / `ACTION_PROCESS_TEXT`（`text/plain`）を登録し、共有メニューやテキスト選択ポップアップから直接ルビ訳リーダーを開けます。

---

## 2. APK の端末インストール手順

ビルド済み APK: `apps/tauri-app/src-tauri/gen/android/app/build/outputs/apk/arm64/release/app-arm64-release.apk`

### 方法 A: ADB（USB デバッグ）でインストール

```powershell
& "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe" install -r `
  apps\tauri-app\src-tauri\gen\android\app\build\outputs\apk\arm64\release\app-arm64-release.apk
```

### 方法 B: APK を直接スマホへ転送

1. 上記 APK ファイルを Android 端末へ USB / Google Drive 等でコピーし、ファイルマネージャからタップしてインストール（「提供元不明のアプリ」許可が必要な場合は有効化）。
2. 初回起動時に右上の **「モデル管理・設定」** から以下 2 つをダウンロード（Wi-Fi 推奨・レジューム対応）:
   - `Laya Multilingual INT4`（197 MB・必須）
   - `PLaMo 3 Translate 0.8B (Q4_0 Arm推奨)`（550 MB・推奨）
3. 他アプリのブラウザや PDF リーダー等で英文を選択し、**「共有 → Ruby Translate」** またはテキスト選択メニューの **「Ruby Translate」** を選ぶと自動でルビ訳が始まります。

---

## 3. 再ビルドコマンド

```powershell
# 1. Android 向け Rust ネイティブライブラリ (.so) を再ビルドする場合
cmd /c "scripts\run_tauri_android.cmd build --apk --target aarch64"

# 2. Gradle で署名済み arm64-v8a APK のみをパッケージングする場合
cmd /c "scripts\build_android_apk.cmd"
```

> **Windows 開発環境メモ**: Windows で `SeCreateSymbolicLinkPrivilege`（開発者モード）がオフの環境では `tauri android build` の末尾（`.so` の symlink 作成）で失敗するため、`scripts\build_android_apk.cmd` で `.so` をコピーして `gradlew.bat assembleArm64Release` を呼び出す構成にしています。
