' Avviatore Gaia Show senza finestra (esecuzione automatica e icona "Avvia servizi").
' Node portatile dell'installazione in ..\node; se ne e' gia' acceso uno, host.js esce da solo.
Set fso = CreateObject("Scripting.FileSystemObject")
hostDir = fso.GetParentFolderName(WScript.ScriptFullName)
root = fso.GetParentFolderName(hostDir)
node = root & "\node\node.exe"
If Not fso.FileExists(node) Then node = "node.exe"
Set sh = CreateObject("WScript.Shell")
sh.CurrentDirectory = hostDir
sh.Run """" & node & """ """ & hostDir & "\host.js""", 0, False
