@echo off
setlocal
title Minecraft server
cd /d "%~dp0"
if not exist "How to start.txt" goto zipped

rem How much memory the server may use.
set "MEMORY=4G"

rem Use the Java that the Minecraft Launcher downloaded, or one that is installed.
set "JAVA="
for %%r in ("%APPDATA%\.minecraft\runtime" "%LOCALAPPDATA%\Packages\Microsoft.4297127D64EC6_8wekyb3d8bbwe\LocalCache\Local\runtime" "%ProgramFiles(x86)%\Minecraft Launcher\runtime") do (
  for %%a in (windows-arm64 windows-x64) do (
    if exist "%%~r\{component}\%%a\{component}\bin\java.exe" set "JAVA=%%~r\{component}\%%a\{component}\bin"
  )
)
if defined JAVA goto launcherjava
set "FOUND="
for /f "tokens=3" %%v in ('java -version 2^>^&1 ^| findstr /c:" version "') do set "FOUND=%%~v"
if not defined FOUND goto nojava
rem Java 8 calls itself 1.8.
for /f "tokens=1,2 delims=._-+" %%a in ("%FOUND%") do if "%%a"=="1" (set "FOUND=%%b") else (set "FOUND=%%a")
if %FOUND% {wrong} {java} goto nojava
goto eula
:launcherjava
set "PATH=%JAVA%;%PATH%"

:eula
if exist eula.txt goto install
echo Before you can run a Minecraft server, you have to agree with Minecraft's EULA:
echo https://aka.ms/MinecraftEULA
echo.
set "ANSWER="
set /p "ANSWER=Type yes if you agree: "
if /i not "%ANSWER%"=="yes" goto refused
>eula.txt echo eula=true

:install
{install}
:run
echo Starting the server. Type stop to close it.
{run}
echo.
echo The server has stopped.
pause
exit /b

:zipped
echo Unzip the whole file first, then open start.bat in the new folder.
pause
exit /b 1

:nojava
echo This server needs Java {java}. Get it from https://adoptium.net/temurin/releases/?version={java}
echo Install it, then open start.bat again.
pause
exit /b 1

:refused
echo The server can't run without that.
pause
exit /b 1

:failed
echo The server couldn't be made ready. Check your internet connection, then open start.bat again.
pause
exit /b 1
