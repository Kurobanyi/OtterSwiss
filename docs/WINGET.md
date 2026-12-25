# Publicar OtterSwiss en WinGet (`microsoft/winget-pkgs`)

Esta guía describe los pasos para enviar el manifiesto singleton [`packaging/winget/Kurobanyi.OtterSwiss.yaml`](../packaging/winget/Kurobanyi.OtterSwiss.yaml) al repositorio oficial [`microsoft/winget-pkgs`](https://github.com/microsoft/winget-pkgs).

## 1. Obtener el SHA-256 del instalador publicado

Una vez que GitHub Actions publique la release `v7.5.0`, descarga `OtterSwiss-Setup-v7.5.0.exe` y calcula su hash:

- **Windows (PowerShell):**
  ```powershell
  (Get-FileHash .\OtterSwiss-Setup-v7.5.0.exe -Algorithm SHA256).Hash.ToUpper()
  ```
- **Linux / macOS:**
  ```bash
  sha256sum OtterSwiss-Setup-v7.5.0.exe | awk '{print toupper($1)}'
  ```

Reemplaza el valor de marcador `0000...0000` en `InstallerSha256` dentro de `packaging/winget/Kurobanyi.OtterSwiss.yaml`.

## 2. Validar el manifiesto localmente

En Windows con `winget` instalado:

```powershell
winget validate --manifest packaging\winget
```

Opcionalmente, prueba la instalación local (requiere `EnableLocalManifestFiles` en `winget settings`):

```powershell
winget settings --enable LocalManifestFiles
winget install --manifest packaging\winget
winget uninstall Kurobanyi.OtterSwiss
```

## 3. Enviar el PR a `microsoft/winget-pkgs`

### Opción A: `wingetcreate` (recomendada)

```powershell
wingetcreate new https://github.com/Kurobanyi/OtterSwiss/releases/download/v7.5.0/OtterSwiss-Setup-v7.5.0.exe
```

Para versiones posteriores:

```powershell
wingetcreate update --urls https://github.com/Kurobanyi/OtterSwiss/releases/download/vX.Y.Z/OtterSwiss-Setup-vX.Y.Z.exe --version X.Y.Z --submit Kurobanyi.OtterSwiss
```

### Opción B: Pull Request manual

1. Haz fork de `https://github.com/microsoft/winget-pkgs`.
2. Copia `packaging/winget/Kurobanyi.OtterSwiss.yaml` a:
   ```
   manifests/k/Kurobanyi/OtterSwiss/7.5.0/Kurobanyi.OtterSwiss.yaml
   ```
3. Crea una rama, haz commit descriptivo y abre un PR contra `microsoft/winget-pkgs:master`.
4. Verifica que pasen las comprobaciones automáticas del bot de validación de WinGet.
