# Ends only the browsers that the tests started, recognised by their profile folder, and removes those folders.
param([string]$Shots)
$Shots = $Shots.Replace('/', '\')
Get-CimInstance Win32_Process -Filter "Name='msedge.exe'" | Where-Object { $_.CommandLine -and $_.CommandLine.Replace('/', '\').Contains("$Shots\edge") } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
Start-Sleep -Milliseconds 500
Get-ChildItem $Shots -Directory -Filter 'edge*' | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
"test browsers cleaned"
