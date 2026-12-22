$ErrorActionPreference = "Stop"

$sdk      = "C:\docsuite_tools\android-sdk"
$bt       = "$sdk\build-tools\35.0.0"
$platform = "$sdk\platforms\android-35\android.jar"
$jdk      = "C:\Program Files\Eclipse Adoptium\jdk-17.0.21.10002-hotspot\bin"
$root     = "c:\Users\Abhir\Downloads\Coding\FIRETVCLEAN\discord-phoenix-rust"
$proj     = "$root\wearos-bridge"
$build    = "$proj\build"
$outApk   = "$root\dist\Phoenix-Discord-Phone-Bridge.apk"

Remove-Item "$build" -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path "$build\gen","$build\classes","$build\dex","$root\dist" | Out-Null

python -c @"
import os
from PIL import Image
src = Image.open(r'$root\assets\phoenix-1024.png').convert('RGBA')
for folder, sz in [('mipmap-mdpi',48),('mipmap-hdpi',72),('mipmap-xhdpi',96),('mipmap-xxhdpi',144),('mipmap-xxxhdpi',192)]:
    d = os.path.join(r'$proj\res', folder)
    os.makedirs(d, exist_ok=True)
    src.resize((sz, sz), Image.Resampling.LANCZOS).save(os.path.join(d, 'ic_launcher.png'))
"@

& "$bt\aapt2.exe" compile --dir "$proj\res" -o "$build\res.zip"
if ($LASTEXITCODE -ne 0) { throw "aapt2 compile failed" }
& "$bt\aapt2.exe" link -I $platform --manifest "$proj\AndroidManifest.xml" --java "$build\gen" -o "$build\unsigned.apk" "$build\res.zip"
if ($LASTEXITCODE -ne 0) { throw "aapt2 link failed" }
$javaFiles = Get-ChildItem "$proj\src","$build\gen" -Recurse -Filter "*.java" | Select-Object -ExpandProperty FullName
& "$jdk\javac.exe" -encoding UTF-8 --release 11 -classpath $platform -d "$build\classes" $javaFiles
if ($LASTEXITCODE -ne 0) { throw "javac failed" }
$classFiles = Get-ChildItem "$build\classes" -Recurse -Filter "*.class" | Select-Object -ExpandProperty FullName
& "$bt\d8.bat" --lib $platform --min-api 26 --output "$build\dex" $classFiles
if ($LASTEXITCODE -ne 0) { throw "d8 failed" }
Add-Type -AssemblyName System.IO.Compression.FileSystem
Copy-Item "$build\unsigned.apk" "$build\withdex.apk" -Force
$zip = [System.IO.Compression.ZipFile]::Open("$build\withdex.apk", 'Update')
[System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, "$build\dex\classes.dex", "classes.dex") | Out-Null
$zip.Dispose()
& "$bt\zipalign.exe" -f -p 4 "$build\withdex.apk" "$build\aligned.apk"
if ($LASTEXITCODE -ne 0) { throw "zipalign failed" }
$ks = "$env:USERPROFILE\.android\debug.keystore"
& "$bt\apksigner.bat" sign --ks $ks --ks-pass pass:android --key-pass pass:android --out $outApk "$build\aligned.apk"
if ($LASTEXITCODE -ne 0) { throw "apksigner failed" }
& "$bt\apksigner.bat" verify $outApk
if ($LASTEXITCODE -ne 0) { throw "verify failed" }
Write-Output "BRIDGE_APK_OK: $outApk ($([math]::Round((Get-Item $outApk).Length/1KB,1)) KB)"
