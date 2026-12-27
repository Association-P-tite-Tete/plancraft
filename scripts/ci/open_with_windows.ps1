# Double-clic sur un projet (Windows, S25.9/REQ-01, REQ-02) : après l'installation NSIS silencieuse,
# lancer le fichier .plancraft lui-même (l'équivalent du double-clic : Windows choisit
# l'application) doit ouvrir le projet.
#
# Usage : open_with_windows.ps1 -Setup <...-setup.exe> -Cli <plancraft-cli.exe> [-Out dossier]
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Cli, [string]$Out = "sortie-desktop")
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$work = Join-Path $env:RUNNER_TEMP "double-clic"
New-Item -ItemType Directory -Force $work | Out-Null
Start-Process -Wait -FilePath (Resolve-Path $Setup) -ArgumentList "/S"

$project = Join-Path $work "projet.plancraft"
@{ version = 1; steps = @(
    @{ id = "p"; command = "project.new"; input = @{ name = "Double-clic" } },
    @{ command = "project.save"; input = @{ doc = '$ref:p.doc'; path = $project } }
  ) } | ConvertTo-Json -Depth 6 | Set-Content -Encoding utf8NoBOM (Join-Path $work "creer.json")
& $Cli run (Join-Path $work "creer.json") | Out-Null
if ($LASTEXITCODE -ne 0) { throw "projet d'essai non créé" }

$classes = "Registry::HKEY_CLASSES_ROOT"
$id = (Get-Item "$classes\.plancraft").GetValue("")
$command = (Get-Item "$classes\$id\shell\open\command").GetValue("")
$icon = (Get-Item "$classes\$id\DefaultIcon").GetValue("")
"type : $id"; "commande : $command"; "icône : $icon"
if (-not $command -or -not $icon) { throw "association .plancraft incomplète" }

$report = Join-Path $Out "double-clic-windows.json"
Remove-Item -ErrorAction Ignore "$report*"
$env:PLANCRAFT_SMOKE = $report
$env:PLANCRAFT_DATA_DIR = Join-Path $work "donnees"
Start-Process $project
for ($i = 0; $i -lt 240 -and -not (Test-Path $report); $i++) { Start-Sleep -Milliseconds 500 }
if (-not (Test-Path $report)) { throw "le double-clic n'ouvre pas PlanCraft" }
Start-Sleep 1
$name = (Get-Content -Raw -Encoding utf8 $report | ConvertFrom-Json).status.project
if ($name -ne "Double-clic") { throw "double-clic : projet affiché « $name »" }
"double-clic : projet ouvert"
