# Üretilen projeleri gerçekten derleyen (yavaş, ağ gerektiren) testleri çalıştırır.
$env:NASCORE_BUILD_TESTS = '1'
dotnet test "$PSScriptRoot\..\tests\Nascore.Generators.Tests" -c Release --filter Generate_ProducesBuildableProject
