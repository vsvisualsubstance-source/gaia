@echo off
rem Plancia a schermo intero (kiosk). Si esce con Alt+F4. Vedi tools\regia-chrome.js
cd /d C:\gaia\plancia
node tools\regia-chrome.js --kiosk %*
