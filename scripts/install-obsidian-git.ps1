$d = Join-Path $PSScriptRoot '..\.obsidian\plugins\obsidian-git'
New-Item -ItemType Directory -Force $d | Out-Null
foreach ($f in 'main.js', 'manifest.json', 'styles.css') {
    Invoke-WebRequest -UseBasicParsing -Uri "https://github.com/Vinzent03/obsidian-git/releases/latest/download/$f" -OutFile (Join-Path $d $f)
}
Get-ChildItem $d | Select-Object Name, Length
Get-Content (Join-Path $d 'manifest.json') -Raw | ConvertFrom-Json | Select-Object id, version, minAppVersion
