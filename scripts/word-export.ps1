# Export .docx files in a directory to Word reference PDFs via Word ExportAsFixedFormat.
# Existing reference PDFs are kept unless -Force is passed; -Recurse also visits subdirectories.
param(
    [Parameter(Mandatory = $true)][string]$Source,
    [Parameter(Mandatory = $true)][string]$Target,
    [switch]$Force,
    [switch]$Recurse
)

$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $Target | Out-Null

$gciArgs = @{ LiteralPath = $Source; Filter = "*.docx" }
if ($Recurse) { $gciArgs.Recurse = $true }

$word = New-Object -ComObject Word.Application
$word.Visible = $false
$word.DisplayAlerts = 0
$count = 0
try {
    Get-ChildItem @gciArgs | ForEach-Object {
        $relDir = ""
        if ($Recurse) {
            $relDir = $_.DirectoryName.Substring((Resolve-Path $Source).Path.TrimEnd('\').Length).TrimStart('\')
        }
        $destDir = if ($relDir) { Join-Path $Target $relDir } else { $Target }
        New-Item -ItemType Directory -Force -Path $destDir | Out-Null
        $pdf = Join-Path $destDir ($_.BaseName + ".pdf")
        if ((Test-Path -LiteralPath $pdf) -and -not $Force) { return }
        Write-Output "exporting $($_.Name)"
        $doc = $word.Documents.Open($_.FullName, $false, $true)
        try {
            $doc.ExportAsFixedFormat($pdf, 17)
            $count++
        } finally {
            $doc.Close(0)
        }
    }
} finally {
    $word.Quit()
}

Write-Output "Exported $count reference PDF(s) to $Target"
