$r = Invoke-WebRequest -Uri 'https://www.bing.com/search?q=site%3Alinkedin.com%2Fin+mehdi-berel' -Headers @{'user-agent'='Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36'} -UseBasicParsing
$count = ([regex]::Matches($r.Content, 'linkedin\.com/in')).Count
Write-Host "Occurrences of linkedin.com/in: $count"
$matches = [regex]::Matches($r.Content, 'linkedin\.com/in')
foreach ($m in $matches) {
    $start = [Math]::Max(0, $m.Index - 20)
    $len = [Math]::Min(80, $r.Content.Length - $start)
    Write-Host "  at $($m.Index): ...$($r.Content.Substring($start, $len))..."
}
