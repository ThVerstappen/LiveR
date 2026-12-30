@echo off
setlocal EnableExtensions DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
if not exist "bin\liver.exe" goto :incomplete
set "SYS=%SystemRoot%\System32"
if exist "%SystemRoot%\Sysnative\cmd.exe" set "SYS=%SystemRoot%\Sysnative"
for %%F in (vcruntime140.dll vcruntime140_1.dll msvcp140.dll) do if not exist "%SYS%\%%F" goto :msvc
set "GST=%GSTREAMER_1_0_ROOT_MSVC_X86_64%"
if not defined GST if exist "%LOCALAPPDATA%\Programs\gstreamer\1.0\msvc_x86_64\bin\gstreamer-1.0-0.dll" set "GST=%LOCALAPPDATA%\Programs\gstreamer\1.0\msvc_x86_64"
if not defined GST if exist "%ProgramW6432%\gstreamer\1.0\msvc_x86_64\bin\gstreamer-1.0-0.dll" set "GST=%ProgramW6432%\gstreamer\1.0\msvc_x86_64"
if not defined GST set "GST=%SystemDrive%\gstreamer\1.0\msvc_x86_64"
if not exist "%GST%\libexec\gstreamer-1.0\gst-plugin-scanner.exe" goto :runtime
set "DLLS=ffi-7.dll gio-2.0-0.dll glib-2.0-0.dll gmodule-2.0-0.dll gobject-2.0-0.dll gstapp-1.0-0.dll gstaudio-1.0-0.dll gstbase-1.0-0.dll gstcodecparsers-1.0-0.dll gstcodecs-1.0-0.dll gstd3d11-1.0-0.dll gstd3dshader-1.0-0.dll gstdxva-1.0-0.dll gstpbutils-1.0-0.dll gstreamer-1.0-0.dll gstriff-1.0-0.dll gstrtp-1.0-0.dll gsttag-1.0-0.dll gstvideo-1.0-0.dll intl-8.dll orc-0.4-0.dll pcre2-8-0.dll z-1.dll openh264-7.dll"
set "PLUGINS=gstapp.dll gstcoreelements.dll gstd3d11.dll gstisomp4.dll gstvideoconvertscale.dll gstvideoparsersbad.dll gstopenh264.dll"
for %%F in (%DLLS%) do if not exist "%GST%\bin\%%F" goto :runtime
for %%F in (%PLUGINS%) do if not exist "%GST%\lib\gstreamer-1.0\%%F" goto :runtime

rem Use LiveR's private plugin layout without shipping any runtime files.
set "FLAGS=/r:0 /w:0 /nfl /ndl /njh /njs /np"
"%SYS%\robocopy.exe" "%GST%\bin" "%~dp0bin" %DLLS% %FLAGS% >nul
if errorlevel 8 goto :copy_failed
"%SYS%\robocopy.exe" "%GST%\lib\gstreamer-1.0" "%~dp0lib\gstreamer-1.0" %PLUGINS% %FLAGS% >nul
if errorlevel 8 goto :copy_failed
"%SYS%\robocopy.exe" "%GST%\libexec\gstreamer-1.0" "%~dp0bin" gst-plugin-scanner.exe %FLAGS% >nul
if errorlevel 8 goto :copy_failed
ver >nul
start "" /b "%~dp0bin\liver.exe"
exit /b %errorlevel%

:copy_failed
echo Exit LiveR and extract the ZIP into an empty folder you can write to.
goto :failure

:incomplete
echo Extract the entire ZIP to a local folder before starting LiveR.
goto :failure
:runtime
echo Install the GStreamer 1.28.10 MSVC x86_64 runtime from https://gstreamer.freedesktop.org/download/
echo For a custom install set GSTREAMER_1_0_ROOT_MSVC_X86_64 to the folder containing bin.
goto :failure
:msvc
echo Install Microsoft Visual C++ v14 x64 from https://learn.microsoft.com/cpp/windows/latest-supported-vc-redist
:failure
pause
exit /b 1
