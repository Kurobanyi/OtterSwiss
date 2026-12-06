# OtterSwiss en Microsoft Store (MSIX)

Guía técnica de compatibilidad para el paquete MSIX de OtterSwiss generado con MSIX Packaging Tool a partir del instalador de Inno Setup.

---

## 1. Detección de paquete y auto-actualizador

- `crate::core::platform::package::is_packaged()` consulta `GetCurrentPackageFullName` (Win32 `appmodel.h` vía `Win32_Storage_Packaging_Appx`) y almacena el resultado en un `OnceLock<bool>`.
- Cuando `is_packaged()` devuelve `true`:
  - `updater::check_update_status()` devuelve `UpdateStatus::ManagedByStore` («Gestionado por Microsoft Store») sin realizar peticiones de red.
  - `updater::check_for_updates()` devuelve `Ok(None)`.
  - `updater::download_and_install_update()` y `updater::launch_installer_and_exit()` devuelven `Err` indicando que las actualizaciones están gestionadas por Microsoft Store.
  - `src/ui/app.rs` omite la consulta al arranque y oculta la insignia y el modal de actualización.
  - `src/ui/views/settings.rs` muestra la sección **«Versión de Microsoft Store»** con la lista de comprobación manual.

---

## 2. Virtualización del registro (`HKCU`)

Por defecto, Windows redirige las escrituras a `HKEY_CURRENT_USER` dentro de un paquete MSIX hacia la colmena privada del paquete. Sin exclusiones en `AppxManifest.xml`, los tweaks de Explorador, ratón, privacidad, teclado o GameDVR no tendrían efecto real en Windows.

### Soporte por versión de Windows (verificado en Microsoft Learn)

1. **Capacidad restringida obligatoria (`rescap`):** tanto la desactivación en Windows 10 como las exclusiones por clave en Windows 11 exigen declarar:
   ```xml
   <rescap:Capability Name="unvirtualizedResources"/>
   ```
   - **Riesgo en Store:** `unvirtualizedResources` es una capacidad restringida que requiere justificación en Partner Center.
   - **Pruebas locales:** *App Installer* rechaza instalar paquetes que incluyan `unvirtualizedResources`; para pruebas locales usa `Add-AppxPackage` en PowerShell.

2. **Windows 10 (1903 / build 18362+):** no admite `ExcludedKeys` selectivo; requiere `desktop6:RegistryWriteVirtualization` (`disabled`), que desactiva toda la virtualización de escritura en `HKCU` para el paquete.
3. **Windows 11 (Virtualización flexible, esquema build 20348+):** `virtualization:RegistryWriteVirtualization` + `<virtualization:ExcludedKeys>` excluye solo las claves listadas. Si se declaran **ambos** (`desktop6` y `virtualization`), Windows 10 usa `desktop6` y Windows 11 usa las claves selectivas.

### Fragmento de manifiesto verificado (sincronizado con `hkcu_keys_for_manifest()`)

> **Contrato automático:** El test `store_manifest_doc_matches_hkcu_keys` en `src/core/optimize/tweaks_catalog.rs` falla si agregas una clave `RegHive::Hkcu` en `REGISTRY_TWEAKS` sin actualizar estas líneas.

```xml
<!-- Espacios de nombres requeridos en <Package ...> -->
<!--
  xmlns:rescap="http://schemas.microsoft.com/appx/manifest/foundation/windows10/restrictedcapabilities"
  xmlns:desktop6="http://schemas.microsoft.com/appx/manifest/desktop/windows10/6"
  xmlns:virtualization="http://schemas.microsoft.com/appx/manifest/virtualization/windows10"
  IgnorableNamespaces="... rescap desktop6 virtualization"
-->

<Capabilities>
  <rescap:Capability Name="runFullTrust"/>
  <rescap:Capability Name="unvirtualizedResources"/>
</Capabilities>

<Properties>
  <!-- Windows 10 (1903+): desactiva virtualización HKCU para el paquete en builds sin Virtualización flexible -->
  <desktop6:RegistryWriteVirtualization>disabled</desktop6:RegistryWriteVirtualization>

  <!-- Windows 11: excluye exclusivamente las claves HKCU generadas desde REGISTRY_TWEAKS -->
  <virtualization:RegistryWriteVirtualization>
    <virtualization:ExcludedKeys>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Control Panel\Accessibility\Keyboard Response</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Control Panel\Accessibility\StickyKeys</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Control Panel\Accessibility\ToggleKeys</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Control Panel\Desktop</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Control Panel\Mouse</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Software\Microsoft\Siuf\Rules</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Explorer\CabinetState</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\GameDVR</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Privacy</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Search</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\Software\Policies\Microsoft\Windows\Explorer</virtualization:ExcludedKey>
      <virtualization:ExcludedKey>HKEY_CURRENT_USER\System\GameConfigStore</virtualization:ExcludedKey>
    </virtualization:ExcludedKeys>
  </virtualization:RegistryWriteVirtualization>
</Properties>
```

---

## 3. Auditoría de elevación (verificada en `engine.rs` y `repair.rs`)

- **Nivel de ejecución inicial:** Ninguno de los binarios declara `requireAdministrator`; se inician en `mediumIL`. Cuando no hay elevación, `StandardModeBanner` ofrece relanzar con UAC (`elevation::relaunch_as_admin(&[cli::ELEVATED])`).
- **`src/core/optimize/engine.rs`:** `require_elevated()` verifica `elevation::is_elevated()?` al inicio de `apply_optimization`, `apply_opt_in_tweak`, `revert_opt_in_tweak` y `revert_all` devolviendo `CoreError::NotElevated` (traducido en `strings.rs` como *«Hace falta ejecutar como administrador»* / *«Administrator rights required»*).
  - **Motivo de seguridad (Patrón 4 en `docs/BUGS.md`):** `backup.json` vive en `C:\ProgramData\OtterSwiss\` con propietario Administradores/SYSTEM para que un usuario estándar no pueda alterarlo antes de un rollback elevado.
- **`src/core/repair.rs`:** `create_restore_point` (`srclient.dll` / `SRSetRestorePointW`), `dism_check_health`, `dism_restore_health`, `sfc_scannow`, `reset_network` y `power_requests` validan `elevation::is_elevated()?` devolviendo `CoreError::NotElevated` si faltan privilegios.
- **Riesgo bajo MSIX:** `relaunch_as_admin` ejecuta `ShellExecuteExW("runas")` sobre `current_exe()` dentro de `WindowsApps`; validar en paquete firmado que el proceso elevado conserve acceso a `libmpv-2.dll` y `%ProgramData%\OtterSwiss` sin requerir `allowElevation`.

---

## 4. Asociaciones de archivo, «Abrir con», alias CLI y menú contextual

### 4.1 Declaraciones verificadas en XML (`uap3:FileTypeAssociation` + `uap5:AppExecutionAlias`)

```xml
<Applications>
  <Application Id="OtterSwiss" Executable="otter_swiss.exe" EntryPoint="Windows.FullTrustApplication">
    <Extensions>
      <uap5:Extension Category="windows.appExecutionAlias">
        <uap5:AppExecutionAlias>
          <uap5:ExecutionAlias Alias="otter_swiss.exe"/>
        </uap5:AppExecutionAlias>
      </uap5:Extension>

      <uap3:Extension Category="windows.fileTypeAssociation">
        <uap3:FileTypeAssociation Name="otterswissarchives">
          <uap:DisplayName>OtterSwiss Archiver</uap:DisplayName>
          <uap:SupportedFileTypes>
            <uap:FileType>.zip</uap:FileType>
            <uap:FileType>.7z</uap:FileType>
            <uap:FileType>.tar</uap:FileType>
            <uap:FileType>.gz</uap:FileType>
            <uap:FileType>.tgz</uap:FileType>
            <uap:FileType>.bz2</uap:FileType>
            <uap:FileType>.xz</uap:FileType>
          </uap:SupportedFileTypes>
          <uap2:SupportedVerbs>
            <uap3:Verb Id="Extract" Parameters='--extract "%1"'>Extraer con OtterSwiss</uap3:Verb>
          </uap2:SupportedVerbs>
        </uap3:FileTypeAssociation>
      </uap3:Extension>

      <uap3:Extension Category="windows.fileTypeAssociation">
        <uap3:FileTypeAssociation Name="otterswiss3d">
          <uap:DisplayName>OtterSwiss 3D Viewer</uap:DisplayName>
          <uap:SupportedFileTypes>
            <uap:FileType>.stl</uap:FileType>
            <uap:FileType>.obj</uap:FileType>
            <uap:FileType>.glb</uap:FileType>
            <uap:FileType>.gltf</uap:FileType>
          </uap:SupportedFileTypes>
          <uap2:SupportedVerbs>
            <uap3:Verb Id="View3D" Parameters='"%1"'>Abrir con OtterSwiss (Visor 3D)</uap3:Verb>
          </uap2:SupportedVerbs>
        </uap3:FileTypeAssociation>
      </uap3:Extension>
    </Extensions>
  </Application>

  <Application Id="OtterSwissPlayer" Executable="otterswiss-player.exe" EntryPoint="Windows.FullTrustApplication">
    <Extensions>
      <uap3:Extension Category="windows.fileTypeAssociation">
        <uap3:FileTypeAssociation Name="otterswissvideo">
          <uap:DisplayName>OtterSwiss Video</uap:DisplayName>
          <uap:SupportedFileTypes>
            <uap:FileType>.mp4</uap:FileType>
            <uap:FileType>.mkv</uap:FileType>
            <uap:FileType>.webm</uap:FileType>
            <uap:FileType>.avi</uap:FileType>
            <uap:FileType>.mov</uap:FileType>
            <uap:FileType>.wmv</uap:FileType>
            <uap:FileType>.flv</uap:FileType>
            <uap:FileType>.m4v</uap:FileType>
            <uap:FileType>.ts</uap:FileType>
            <uap:FileType>.mpg</uap:FileType>
            <uap:FileType>.mpeg</uap:FileType>
          </uap:SupportedFileTypes>
          <uap2:SupportedVerbs>
            <uap3:Verb Id="PlayVideo" Parameters='"%1"'>Reproducir con OtterSwiss</uap3:Verb>
          </uap2:SupportedVerbs>
        </uap3:FileTypeAssociation>
      </uap3:Extension>
    </Extensions>
  </Application>

  <Application Id="OtterSwissAudio" Executable="otterswiss-audio.exe" EntryPoint="Windows.FullTrustApplication">
    <Extensions>
      <uap3:Extension Category="windows.fileTypeAssociation">
        <uap3:FileTypeAssociation Name="otterswissaudio">
          <uap:DisplayName>OtterSwiss Audio</uap:DisplayName>
          <uap:SupportedFileTypes>
            <uap:FileType>.mp3</uap:FileType>
            <uap:FileType>.flac</uap:FileType>
            <uap:FileType>.wav</uap:FileType>
            <uap:FileType>.ogg</uap:FileType>
            <uap:FileType>.opus</uap:FileType>
            <uap:FileType>.m4a</uap:FileType>
            <uap:FileType>.aac</uap:FileType>
            <uap:FileType>.wma</uap:FileType>
            <uap:FileType>.aiff</uap:FileType>
          </uap:SupportedFileTypes>
          <uap2:SupportedVerbs>
            <uap3:Verb Id="PlayAudio" Parameters='"%1"'>Reproducir con OtterSwiss Audio</uap3:Verb>
          </uap2:SupportedVerbs>
        </uap3:FileTypeAssociation>
      </uap3:Extension>
    </Extensions>
  </Application>
</Applications>
```

### 4.2 Punto no declarable solo con XML

- Los verbos de menú contextual genérico sobre `*` (todos los archivos, ej. «Comprimir en .zip») o `Directory` (carpetas) **no** aceptan `Parameters` planos en MSIX: exigen `<desktop4:Extension Category="windows.fileExplorerContextMenus">` apuntando a un `Clsid` COM (`windows.comServer`) que implemente **`IExplorerCommand`**.