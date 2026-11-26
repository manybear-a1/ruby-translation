@echo off
setlocal
set "REPO_ROOT=%~dp0.."
set "ANDROID_HOME=%LOCALAPPDATA%\Android\Sdk"
set "ANDROID_SDK_ROOT=%ANDROID_HOME%"
set "NDK_HOME=%ANDROID_HOME%\ndk\27.2.12479018"
set "ANDROID_NDK_HOME=%NDK_HOME%"
if exist "C:\Program Files\Android\Android Studio\jbr\bin\java.exe" (
  set "JAVA_HOME=C:\Program Files\Android\Android Studio\jbr"
)
set "PATH=%JAVA_HOME%\bin;%PATH%"

set "JNILIBS_ARM64=%REPO_ROOT%\apps\tauri-app\src-tauri\gen\android\app\src\main\jniLibs\arm64-v8a"
if not exist "%JNILIBS_ARM64%" mkdir "%JNILIBS_ARM64%"
copy /y "%REPO_ROOT%\target\aarch64-linux-android\release\libruby_tauri_app_lib.so" "%JNILIBS_ARM64%\libruby_tauri_app_lib.so" > nul
if errorlevel 1 exit /b 1

pushd "%REPO_ROOT%\apps\tauri-app\src-tauri\gen\android"
call gradlew.bat assembleArm64Release -x rustBuildArm64Release --no-daemon
set "RC=%ERRORLEVEL%"
popd
exit /b %RC%
