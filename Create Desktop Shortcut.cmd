@echo off
set "APP=%~dp0Notepad-of-Exile-Mini.exe"
powershell -NoProfile -WindowStyle Hidden -Command ^
 "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('%USERPROFILE%\Desktop\Notepad of Exile Mini.lnk');$s.TargetPath='%APP%';$s.WorkingDirectory='%~dp0';$s.IconLocation='%APP%,0';$s.Save()"
