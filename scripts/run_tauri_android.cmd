@echo off
setlocal
set "REPO_ROOT=%~dp0.."
set "ANDROID_HOME=%LOCALAPPDATA%\Android\Sdk"
set "ANDROID_SDK_ROOT=%ANDROID_HOME%"
set "NDK_HOME=%ANDROID_HOME%\ndk\27.2.12479018"
set "ANDROID_NDK_HOME=%NDK_HOME%"
set "ANDROID_NDK=%NDK_HOME%"
set "ANDROID_NDK_ROOT=%NDK_HOME%"
set "ANDROID_API_LEVEL=28"
if exist "C:\Program Files\Android\Android Studio\jbr\bin\java.exe" (
  set "JAVA_HOME=C:\Program Files\Android\Android Studio\jbr"
)
set "PATH=%JAVA_HOME%\bin;C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin;C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja;%PATH%"
set "LIBCLANG_PATH=%REPO_ROOT%\.tools\libclang\clang\native"
set "CMAKE_GENERATOR=Ninja"
set "GGML_CPU_ARM_ARCH=armv8.2-a+dotprod+fp16"
call "%REPO_ROOT%\apps\tauri-app\node_modules\.bin\tauri.cmd" android %*
exit /b %ERRORLEVEL%
