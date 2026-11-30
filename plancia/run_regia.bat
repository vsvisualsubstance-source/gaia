@echo off
rem Plancia in una finestra Chrome dedicata (senza schede), mai rallentata in secondo piano,
rem ricaricata se si blocca. Vedi tools\regia-chrome.js. Per lo schermo intero: run_regia_kiosk.bat
cd /d C:\gaia\plancia
node tools\regia-chrome.js %*
