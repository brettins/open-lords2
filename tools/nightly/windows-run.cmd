@echo off
rem #337: copied into the VM by tools/nightly/windows.sh and run on its desktop.
set LORDS2_REMOTE=C:\l2\remote
set LORDS2_SAVES=C:\l2\data
set RUST_BACKTRACE=1
C:\l2\build\l2-game.exe C:\l2\game --no-sound 2> C:\l2\game.log
echo %ERRORLEVEL%> C:\l2\exit.txt
