' ============================================================
'  PERFOMANCE Agent - launcher tersembunyi
'  Menjalankan "perfomance.exe agent --silent" di latar belakang
'  tanpa menampilkan jendela konsol apa pun.
'  Dipakai oleh START_AGENT.bat - jangan dihapus.
' ============================================================

Dim shell, fso, folder, exePath
Set shell = CreateObject("WScript.Shell")
Set fso = CreateObject("Scripting.FileSystemObject")

folder = fso.GetParentFolderName(WScript.ScriptFullName)
exePath = folder & "\perfomance.exe"

If Not fso.FileExists(exePath) Then
  MsgBox "perfomance.exe tidak ditemukan di:" & vbCrLf & exePath & vbCrLf & vbCrLf & _
         "Pastikan file ini berada di folder yang sama dengan perfomance.exe", _
         vbCritical, "PERFOMANCE Agent"
  WScript.Quit 1
End If

shell.CurrentDirectory = folder

' Angka 0 = jendela tersembunyi, False = tidak menunggu proses selesai
shell.Run """" & exePath & """ agent --silent", 0, False
