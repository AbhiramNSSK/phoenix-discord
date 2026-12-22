$ErrorActionPreference = "Stop"

$sdk      = "C:\docsuite_tools\android-sdk"
$bt       = "$sdk\build-tools\35.0.0"
$platform = "$sdk\platforms\android-35\android.jar"
$jdk      = "C:\Program Files\Eclipse Adoptium\jdk-17.0.21.10002-hotspot\bin"

$root     = "c:\Users\Abhir\Downloads\Coding\FIRETVCLEAN\discord-phoenix-rust"
$wear     = "$root\wearos"
$build    = "$wear\build"
$dist     = "$root\dist"
$outApk   = "$dist\Phoenix-Discord-0.4.0-wearos.apk"

New-Item -ItemType Directory -Force -Path $build, $dist, "$build\gen", "$build\classes", "$build\dex" | Out-Null
Remove-Item "$build\*" -Recurse -Force
New-Item -ItemType Directory -Force -Path "$build\gen", "$build\classes", "$build\dex" | Out-Null

# 1. Generate circular-safe full-bleed launcher icons (prevents Wear OS corner clipping)
python -c @"
import os
from PIL import Image, ImageDraw
src = Image.open(r'$root\assets\phoenix-1024.png').convert('RGBA')
for folder, sz in [('mipmap-mdpi',48),('mipmap-hdpi',72),('mipmap-xhdpi',96),('mipmap-xxhdpi',144),('mipmap-xxxhdpi',192)]:
    d = os.path.join(r'$wear\res', folder)
    os.makedirs(d, exist_ok=True)
    canvas = Image.new('RGBA', (sz, sz), (0, 0, 0, 0))
    inner_sz = int(round(sz * 0.88))
    inner = src.resize((inner_sz, inner_sz), Image.Resampling.LANCZOS)
    # Draw smooth circular mask matching Wear OS app drawer
    mask = Image.new('L', (sz, sz), 0)
    md = ImageDraw.Draw(mask)
    md.ellipse((0, 0, sz - 1, sz - 1), fill=255)
    bg = Image.new('RGBA', (sz, sz), (112, 74, 212, 255))
    bg.alpha_composite(inner, ((sz - inner_sz) // 2, (sz - inner_sz) // 2))
    canvas.paste(bg, (0, 0), mask=mask)
    canvas.save(os.path.join(d, 'ic_launcher.png'))
print('Generated circular-safe Wear OS mipmap icons.')
"@

# 2. Compile resources (aapt2)
& "$bt\aapt2.exe" compile --dir "$wear\res" -o "$build\res.zip"
if ($LASTEXITCODE -ne 0) { throw "aapt2 compile failed" }

# 3. Link manifest + resources -> unsigned APK + R.java
& "$bt\aapt2.exe" link `
  -I $platform `
  --manifest "$wear\AndroidManifest.xml" `
  --java "$build\gen" `
  -o "$build\unsigned.apk" `
  "$build\res.zip"
if ($LASTEXITCODE -ne 0) { throw "aapt2 link failed" }

# 4. Compile Java sources (MainActivity + R.java)
$javaFiles = Get-ChildItem "$wear\src","$build\gen" -Recurse -Filter "*.java" | Select-Object -ExpandProperty FullName
& "$jdk\javac.exe" -encoding UTF-8 --release 11 -classpath $platform -d "$build\classes" $javaFiles
if ($LASTEXITCODE -ne 0) { throw "javac failed" }

# 5. Convert bytecode to DEX (d8)
$classFiles = Get-ChildItem "$build\classes" -Recurse -Filter "*.class" | Select-Object -ExpandProperty FullName
& "$bt\d8.bat" --lib $platform --min-api 30 --output "$build\dex" $classFiles
if ($LASTEXITCODE -ne 0) { throw "d8 failed" }

# 6. Inject classes.dex into APK
Add-Type -AssemblyName System.IO.Compression.FileSystem
Copy-Item "$build\unsigned.apk" "$build\withdex.apk" -Force
$zip = [System.IO.Compression.ZipFile]::Open("$build\withdex.apk", 'Update')
[System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, "$build\dex\classes.dex", "classes.dex") | Out-Null
$zip.Dispose()

# 7. Zipalign
& "$bt\zipalign.exe" -f -p 4 "$build\withdex.apk" "$build\aligned.apk"
if ($LASTEXITCODE -ne 0) { throw "zipalign failed" }

# 8. Debug keystore (generate once) + sign APK
$ks = "$env:USERPROFILE\.android\debug.keystore"
New-Item -ItemType Directory -Force -Path "$env:USERPROFILE\.android" | Out-Null
if (-not (Test-Path $ks)) {
  & "$jdk\keytool.exe" -genkeypair -v -keystore $ks -storepass android -alias androiddebugkey -keypass android -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US" | Out-Null
}
& "$bt\apksigner.bat" sign --ks $ks --ks-pass pass:android --key-pass pass:android --out $outApk "$build\aligned.apk"
if ($LASTEXITCODE -ne 0) { throw "apksigner failed" }

& "$bt\apksigner.bat" verify $outApk
if ($LASTEXITCODE -ne 0) { throw "apksigner verify failed" }

$sz = (Get-Item $outApk).Length
Write-Output "WEAROS_APK_OK: $outApk ($([math]::Round($sz/1KB,1)) KB)"
