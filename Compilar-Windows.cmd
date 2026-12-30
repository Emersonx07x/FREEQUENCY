@echo off
setlocal
set "VERIFY=--verify"
if /i "%~1"=="--compile-only" set "VERIFY="
if not "%~1"=="" if /i not "%~1"=="--compile-only" (
  echo Uso: Compilar-Windows.cmd [--compile-only]
  exit /b 2
)
set "MSYS2=C:\msys64"
if not exist "%MSYS2%\msys2_shell.cmd" (
  echo Instale o MSYS2 em C:\msys64: https://www.msys2.org/
  echo Depois abra o terminal UCRT64, atualize com pacman -Syu e repita.
  pause
  exit /b 2
)
cd /d "%~dp0"
call "%MSYS2%\msys2_shell.cmd" -defterm -no-start -here -ucrt64 -c "bash scripts/freequency/build-windows.sh --install-deps %VERIFY%"
set "RESULT=%ERRORLEVEL%"
if not "%RESULT%"=="0" echo A compilacao falhou. Veja o erro acima.
pause
exit /b %RESULT%
