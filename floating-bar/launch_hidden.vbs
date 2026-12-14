Set WshShell = CreateObject("WScript.Shell")
Set fso = CreateObject("Scripting.FileSystemObject")
scriptDir = fso.GetParentFolderName(WScript.ScriptFullName)
WshShell.CurrentDirectory = scriptDir
If Not fso.FileExists(scriptDir & "\data\cangjie_bar.db") Then
    WshShell.Run "cmd /c python build_db.py", 1, True
End If
WshShell.Run "pythonw app.py", 0, False
