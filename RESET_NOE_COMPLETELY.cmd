@echo off
title Reset Notepad of Exile Mini

taskkill /F /IM Notepad-of-Exile-Mini.exe >nul 2>&1
taskkill /F /IM notepad_on_top.exe >nul 2>&1
taskkill /F /IM noe_mini.exe >nul 2>&1

rmdir /S /Q "%APPDATA%\noe-mini" 2>nul
rmdir /S /Q "%LOCALAPPDATA%\noe-mini" 2>nul
del /F /Q "%TEMP%\noe-mini*" >nul 2>&1

exit /b 0
