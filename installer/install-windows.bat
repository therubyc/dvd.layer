@echo off
rem dvd.layer installer for Windows: copies the VST3 and the CLAP to the standard folders.
rem Double click it. Windows asks for administrator rights (Program Files needs them).
setlocal
set "NAME=dvd.layer"
net session >nul 2>&1
if %errorlevel% neq 0 (
  powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
  exit /b
)
set "SRC=%~dp0"
set "VST3=%CommonProgramFiles%\VST3"
set "CLAP=%CommonProgramFiles%\CLAP"
echo.
echo   Installing %NAME% ...
echo.
if not exist "%SRC%%NAME%.vst3" (
  echo   %NAME%.vst3 not found next to this file. Unzip the whole folder first.
  pause
  exit /b 1
)
rem files from the internet are blocked until unblocked
powershell -NoProfile -Command "Get-ChildItem -LiteralPath '%SRC%' -Recurse | Unblock-File" >nul 2>&1
if not exist "%VST3%" mkdir "%VST3%"
if not exist "%CLAP%" mkdir "%CLAP%"
if exist "%VST3%\%NAME%.vst3" rmdir /s /q "%VST3%\%NAME%.vst3"
xcopy "%SRC%%NAME%.vst3" "%VST3%\%NAME%.vst3\" /e /i /y /q >nul
if exist "%SRC%%NAME%.clap" copy /y "%SRC%%NAME%.clap" "%CLAP%\" >nul
echo   VST3: %VST3%\%NAME%.vst3
echo   CLAP: %CLAP%\%NAME%.clap
echo.
echo   Done. Restart your DAW or rescan plugins.
echo   Fertig. DAW neu starten oder Plugins neu scannen.
echo.
pause
