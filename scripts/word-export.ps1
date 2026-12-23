param(
    [Parameter(Mandatory = $true)][string]$Source,
    [Parameter(Mandatory = $true)][string]$Target,
    [switch]$Force
)

$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force -Path $Target | Out-Null

$word = New-Object -ComObject Word.Application
$word.Visible = $false
$word.DisplayAlerts = 0
$count = 0
try {
    Get-ChildItem -LiteralPath $Source -Filter *.docx | ForEach-Object {
        $pdf = Join-Path $Target ($_.BaseName + ".pdf")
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

"exported $count reference pdf"
