@echo off
setlocal
set "REPO_ROOT=%~dp0.."
if exist "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" (
  call "C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\VC\Auxiliary\Build\vcvars64.bat" > nul
) else if exist "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" (
  call "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" > nul
)
set "PATH=C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin;C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\Ninja;%PATH%"
set "LIBCLANG_PATH=%REPO_ROOT%\.tools\libclang\clang\native"
set "CMAKE_GENERATOR=Ninja"
set "CMAKE_POLICY_DEFAULT_CMP0141=NEW"
set "CMAKE_MSVC_DEBUG_INFORMATION_FORMAT=Embedded"
set "LLAMA_LIB_PROFILE=Release"
call "%REPO_ROOT%\apps\tauri-app\node_modules\.bin\tauri.cmd" %*
exit /b %ERRORLEVEL%
