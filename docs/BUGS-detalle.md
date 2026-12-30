# Expedientes de hallazgos

Causa, evidencia y propuesta por ID. El índice, los abiertos y los patrones viven en `docs/BUGS.md`. Cada ID tiene una sola
sección `###` y un ancla `#id` en minúscula. Los hallazgos van agrupados por prefijo.

## Origen del registro

Auditoría estática completa del 24/11/2026 sobre `main` (`11cb659`, v3.5.1). Se hizo leyendo el código: en la máquina de auditoría
no hay toolchain de Rust, así que nada se compiló, ejecutó ni probó en vivo, y `cargo audit` no se corrió (las dependencias se
cruzaron a mano contra RustSec). Pasadas:

- **Revisión manual** del agente principal (SEC-01, SEC-02, ERR-01, ERR-02, ARQ-01, ARQ-02).
- **security-auditor** en dos áreas: archivos y procesos; configuración del sistema, red y dependencias.
- **code-auditor** en dos áreas: motor de tweaks y rollback; desinstalador, tienda, archivador, limpiador y hardware.
- **design-challenger** sobre todo el producto y la UI.

Los hallazgos duplicados entre agentes se fusionaron en un solo ID. Los marcados **confirmado** fueron re-leídos por el agente
principal contra el código antes de registrarlos. Agentes para repetir la auditoría: `.claude/agents/`.

Leyenda:

- **Afecta**: *Usuario* (quien usa la app), *Sistema* (la máquina queda mal configurada, insegura o con datos perdidos),
  *Atacante local* (un usuario sin privilegios o malware sin elevar puede aprovecharlo), *Desarrollador*.
- **Severidad**: Crítica (escalada de privilegios, ejecución de código o pérdida de datos) · Alta (flujo principal mal o deja el
  sistema inseguro) · Media (se usa pero falla o confunde) · Baja (detalle).
- **Evidencia**: *observado* (lectura citada) · *derivado* (conclusión con razonamiento a la vista) · *inferido* (sospecha) ·
  *confirmado* (re-leído por el agente principal).
- **Estado**: Pendiente · Parcial · Pendiente de decisión · Aceptado · Diferido · Resuelto.

Modelo de amenaza que se usa en `SEC-` (escrito cuando la app pedía `requireAdministrator`; desde `SEC-17` arranca como el usuario y solo la copia elevada, con UAC, corre como admin): todo corre como admin. Un
usuario estándar puede crear carpetas y archivos en `C:\ProgramData` (ACE `BUILTIN\Usuarios:(CI)(WD,AD)` y `CREATOR OWNER:(F)`,
observado con `icacls`) y en `C:\Windows\Temp`; malware sin elevar en la sesión del propio admin controla HKCU, `%APPDATA%`,
`%TEMP%` y `HKCU\Environment`. Lo que OtterSwiss lea de ahí y aplique como admin es superficie de escalada.

# Expedientes · Seguridad (`SEC-`)

<a id="sec-01"></a>
### SEC-01 · El borrado «verificado» borra el archivo aunque la validación de raíz falle
- **Afecta**: Sistema, Atacante local · **Severidad**: Crítica · **Origen**: Revisión manual · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: `delete_verified_file_under` y `delete_verified_empty_dir_under` abren con `FILE_FLAG_DELETE_ON_CLOSE` y después
  comprueban que la ruta final esté bajo `allowed_root`. Si falla, devuelven `Err`, pero al soltar el handle Windows borra igual.
- **Dónde**: `src/core/safe_fs.rs:202-240`, `:247-285`; lo usan `cleaner.rs:162,184`, `uninstaller.rs:1097`, `delete_tree_verified`.
- **Escenario**: en `C:\Windows\Temp` una subcarpeta se cambia por una junction a System32 entre el listado y la lectura; el
  limpiador elevado borra archivos de System32. Borrado arbitrario como admin = primitiva conocida de escalada a SYSTEM.
- **Propuesta**: abrir sin el flag, validar sobre el handle y marcar el borrado con `SetFileInformationByHandle(FileDispositionInfoEx)`.
  Test: ruta que escapa → `Err` y el archivo sigue existiendo. Incluye las instancias de `SEC-25`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `safe_fs` abre sin `DELETE_ON_CLOSE`, valida tipo y raíz sobre el handle y solo después marca el borrado (`FileDispositionInfo`); `path_is_strictly_under` compara por componentes. Test `borrado_fuera_de_raiz_no_borra_nada`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-02"></a>
### SEC-02 · El auto-updater ejecuta como administrador un .exe sin verificar firma ni hash
- **Afecta**: Sistema, Atacante local · **Severidad**: Crítica · **Origen**: Revisión manual · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: `download_and_install_update` descarga con `File::create` (sigue junctions), sin lista blanca de host final, sin tope
  de tamaño, sin SHA-256 ni Authenticode, usa el `asset_name` remoto como nombre y `launch_installer_and_exit` lo lanza con el token
  elevado. La tienda y los runtimes sí usan `trust::secure_download_and_verify`.
- **Dónde**: `src/core/updater.rs:227-388`; UI en `src/ui/mod.rs:312-345`.
- **Escenario**: un usuario estándar pre-crea `ProgramData\OtterSwiss\Updates` como junction (ver `SEC-04`) y reemplaza el instalador
  entre descarga y ejecución. Un compromiso de la cuenta de GitHub también da ejecución como admin en cada cliente.
- **Propuesta**: usar `secure_download_and_verify` con hosts de GitHub y Authenticode (firmar la release) o un hash firmado con clave
  incrustada; sanear `asset_name`; ejecutar desde el handle verificado.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `updater.rs` exige el SHA-256 del `digest` del asset de GitHub, hosts de GitHub, 200 MB máx., nombre saneado y ejecuta desde el handle verificado. Firmante: `UPDATE_SIGNER_CN` queda en `None` hasta que se firmen las releases. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-03"></a>
### SEC-03 · «Revertir» del Debloater escribe en HKLM cualquier clave y valor que diga un JSON envenenable
- **Afecta**: Sistema, Atacante local · **Severidad**: Crítica · **Origen**: security-auditor · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: `revert_registry_debloat` toma colmena, subclave, nombre y `previous_dword` de `debloat_backup.json` y los escribe
  (o borra el valor) sin compararlos con `DEBLOAT_REG_TWEAKS`. `backup_reg_entries` además conserva entradas previas al reescribir.
- **Dónde**: `src/core/debloater.rs:890-933`, `:811-865`; botón en `src/ui/views/debloater.rs:154-158,252-256`.
- **Escenario**: un usuario estándar crea `debloat_backup.json` en `ProgramData\OtterSwiss` (sin endurecer por `SEC-04`; queda como
  dueño aunque luego se endurezca la carpeta) con `HKLM\SOFTWARE\Policies\Microsoft\Windows\Installer\AlwaysInstallElevated=1`. El
  admin pulsa «Revertir» y el usuario instala un MSI como SYSTEM. Variantes: `EnableLUA=0`, borrar cualquier valor de HKLM.
- **Propuesta**: validar cada entrada contra el catálogo (clave, valor, tipo) antes de escribir; rechazar archivos de datos cuyo dueño
  no sea Administradores/SYSTEM.
- **Cierre** (2026-11-24, rama `fix/auditoria`): El rollback del Debloater solo escribe entradas del catálogo, con tipo y bytes exactos; tests `snapshot_del_debloater_solo_del_catalogo`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-04"></a>
### SEC-04 · `ProgramData\OtterSwiss` se crea sin la ACL de solo-admin y no se sanean hijos preexistentes
- **Afecta**: Atacante local · **Severidad**: Alta · **Origen**: security-auditor (las dos áreas) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: el dashboard, DNS, `--rollback` y `uninstall_self` crean o leen la carpeta con `create_dir_all` sin
  `ensure_admin_only_data_dir`. Y `ensure_admin_only_data_dir` solo cambia dueño y DACL de la raíz: los archivos o carpetas que un
  usuario creó antes conservan su dueño (que puede reescribir su DACL), y hay ventana entre `create_dir_all` y `apply_admin_only_acl`.
- **Dónde**: `src/ui/views/dashboard.rs:60-63,129-131`; `src/ui/views/dns.rs:84-87,130-132`; `src/main.rs:295-300`;
  `src/core/uninstaller.rs:1249-1256`; `src/core/trust.rs:93-207`.
- **Escenario**: es el vector de `SEC-02`, `SEC-03`, `SEC-05`, `SEC-09` y `SEC-10`.
- **Propuesta**: un único punto de acceso a la carpeta que la cree con DACL en `CreateDirectory`, tome posesión y resetee la DACL de
  todo hijo (o aborte si hay hijos con otro dueño). Usarlo en todos los sitios.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `ensure_admin_only_data_dir` crea con SDDL solo-admin, reinicia la ACL y falla ante reparse points o hijos de otro dueño. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-05"></a>
### SEC-05 · El instalador verificado se cierra y se vuelve a abrir por ruta para ejecutarlo (TOCTOU)
- **Afecta**: Atacante local · **Severidad**: Alta · **Origen**: security-auditor · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: tras `secure_download_and_verify` se hace `drop(downloaded_file)` y `CreateProcessW` abre el instalador por ruta. La
  carpeta `staging` puede haber sido pre-creada por un usuario (ver `SEC-04`).
- **Dónde**: `src/core/app_store.rs:724-731` → `:843`/`:822`; `src/core/dependencies.rs:299` → `:313`.
- **Escenario**: el usuario reemplaza el `.exe`/`.msi` entre la verificación y la ejecución → ejecución como admin.
- **Propuesta**: mantener el handle verificado abierto sin compartir escritura/borrado hasta que el proceso arranque; staging con nombre
  aleatorio creado con DACL; para MSI, verificar el archivo que abre msiexec.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `trust::reopen_verified_for_exec` reabre compartiendo solo lectura y repite SHA-256/Authenticode antes de ejecutar (tienda, runtimes, updater). Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-06"></a>
### SEC-06 · La purga de restos borra árboles con raíces léxicas tomadas de variables de entorno y rutas de HKCU
- **Afecta**: Sistema, Atacante local · **Severidad**: Alta · **Origen**: security-auditor · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: las raíces permitidas salen de `std::env::var("ProgramFiles")` y similares, se comparan con `target.starts_with(r)`
  sin canonizar, y `delete_tree_verified` recibe como raíz el **padre** del objetivo, así que su chequeo canónico siempre pasa.
  `InstallLocation` puede venir de una entrada HKCU que controla malware sin elevar.
- **Dónde**: `src/core/uninstaller.rs:1195-1238`, `:738-746`; `src/core/safe_fs.rs:293-302`.
- **Escenario**: entrada HKCU Uninstall con `InstallLocation=%LOCALAPPDATA%\Evil\DriverStore`, donde `Evil` es junction a System32
  (o `C:\Program Files\..\Windows\...`). Al desinstalarla, la purga preseleccionada borra System32\DriverStore como admin.
- **Propuesta**: raíces fijas de `SHGetKnownFolderPath`, canonizar objetivo y raíz, rechazar `..` y reparse points en cada componente,
  pasar la raíz real (no el padre), ignorar `InstallLocation` de HKCU fuera del perfil del usuario.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Purga con raíces de `SHGetKnownFolderPath`, ruta canónica, rechazo de junctions y raíz real. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-07"></a>
### SEC-07 · Rutas privilegiadas (y la carga de `nvml.dll`) salen de variables de entorno controlables
- **Afecta**: Atacante local · **Severidad**: Alta · **Origen**: security-auditor (las dos áreas) · **Evidencia**: inferido · **Estado**: Resuelto
- **Qué pasa**: `nvml.dll` se carga desde `%ProgramFiles%\NVIDIA Corporation\NVSMI` sin verificar firma ni usar flags de búsqueda
  seguros; los `UninstallString` de HKLM se expanden con el entorno del proceso; el escaneo de restos usa `%ProgramFiles%`.
- **Dónde**: `src/core/sensors.rs:88-99`; `src/core/win_common.rs:112-120`; `src/core/uninstaller.rs:555-575,750-754,1197-1202`;
  `src/core/dependencies.rs:167-174,213-236`.
- **Escenario**: malware sin elevar define `ProgramFiles` en `HKCU\Environment` y planta una DLL; en un equipo sin NVIDIA OtterSwiss
  elevado la carga (bypass de UAC). Sin probar en vivo que el proceso elevado herede esa variable.
- **Propuesta**: `SHGetKnownFolderPath(FOLDERID_ProgramFiles…)`, expandir con el entorno del sistema, `LoadLibraryExW` con
  `LOAD_LIBRARY_SEARCH_SYSTEM32 | LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR` y Authenticode de NVIDIA.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `win_common::known_folder`/`program_files_dir`; `nvml.dll` con firma de NVIDIA y `LoadLibraryExW` restringido; `UninstallString` expandido con el entorno del sistema o del usuario. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-08"></a>
### SEC-08 · La extracción elevada escribe en carpetas del usuario y sigue junctions intermedias
- **Afecta**: Atacante local · **Severidad**: Alta · **Origen**: security-auditor · **Evidencia**: derivado · **Estado**: Resuelto
- **Qué pasa**: «Extraer aquí» corre como admin. El staging `.extract.*.tmp` hereda la ACL del padre (que controla el usuario) y
  `create_verified_new_file` solo comprueba reparse en el componente final.
- **Dónde**: `src/core/archiver.rs:146-158,238-241,373-376,445-449,567-571`; `src/main.rs:261-271`.
- **Escenario**: una subcarpeta del staging se cambia por una junction a `C:\Windows\System32` a mitad de extracción → escritura de
  archivos nuevos (DLL fantasma) como admin.
- **Propuesta**: extraer des-elevado (token del shell), o abrir cada componente relativo a un handle de directorio verificado y fijar
  DACL de solo-admin en el staging.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Staging de extracción solo-admin y ACL heredada al final; no sigue junctions. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-09"></a>
### SEC-09 · «Restaurar DNS» aplica servidores leídos de un JSON sin validarlos
- **Afecta**: Sistema, Atacante local · **Severidad**: Alta · **Origen**: security-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: solo se valida el GUID; los servidores se aplican tal cual. Si el GUID ya está en el archivo, `record_adapter_before_apply`
  no guarda el estado real.
- **Dónde**: `src/core/dns.rs:456-472`, `:496-502`.
- **Escenario**: un usuario planta `dns_backup.json` con el GUID de la NIC y su DNS; el respaldo legítimo no se guarda y «Restaurar»
  fija el DNS del atacante en todas las NIC (secuestro persistente de resolución).
- **Propuesta**: validar cada IP con `validate_ipv4_dns`/`validate_ipv6_dns`, exigir que la interfaz exista y validar el dueño del archivo.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Restaurar DNS valida IPs y GUID antes de aplicar; tests `rechaza_direcciones_invalidas`, `presets_son_validos`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-10"></a>
### SEC-10 · El rollback del motor no valida bytes, tipo ni planes de energía del respaldo
- **Afecta**: Sistema, Atacante local · **Severidad**: Media · **Origen**: security-auditor (las dos áreas) · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: la lista blanca cubre clave y nombre, pero `raw_bytes`, `value_type` y `key_created` se aplican sin validar, y
  `power_history` solo pasa `parse_guid_strict`.
- **Dónde**: `src/core/registry.rs:147-158,186-188`; `src/core/backup.rs:28-36,110-143`; `src/core/power.rs:251-264`.
- **Escenario**: con `backup.json` envenenado (`SEC-04`): `AllowTelemetry=3`, borrar `HKLM\...\DataCollection` entera, borrar planes OEM.
- **Propuesta**: validar `value_type` contra `spec.value.kind()` y el tamaño de `raw_bytes`; aceptar solo GUID de energía creados por la app.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `RegistrySnapshot::is_valid` limita tipos y tamaño; test `snapshot_valida_catalogo_tipo_y_tamano`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-11"></a>
### SEC-11 · Una entrada HKCU decide qué se purga en HKLM y Program Files
- **Afecta**: Atacante local · **Severidad**: Media · **Origen**: security-auditor · **Evidencia**: derivado · **Estado**: Resuelto
- **Qué pasa**: para apps de HKCU, la búsqueda de restos por subcadena de `DisplayName`/`Publisher` recorre también HKLM, Program Files y ProgramData.
- **Dónde**: `src/core/uninstaller.rs:248-301,766-797,912-1014`.
- **Escenario**: malware crea una entrada HKCU con `DisplayName` = nombre de un antivirus; al «desinstalarla», se proponen
  (preseleccionados) `C:\Program Files\<AV>`, `HKLM\SOFTWARE\<AV>` y sus valores Run.
- **Propuesta**: para apps de HKCU, limitar restos a HKCU y al perfil; coincidencia exacta; nada preseleccionado fuera de la carpeta de instalación.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Apps de HKCU: solo se ofrecen restos en el perfil del usuario y HKCU. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-12"></a>
### SEC-12 · Authenticode sin revocación, solo por CN y con firmantes y mirrors demasiado amplios
- **Afecta**: Sistema · **Severidad**: Media · **Origen**: security-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: `WTD_REVOKE_NONE`; ningún paquete fija thumbprint; qBittorrent acepta el CN `SignPath Foundation` (firma muchos
  proyectos) desde `*.dl.sourceforge.net` (mirrors de terceros). Se acepta cualquier binario viejo firmado por la entidad (downgrade).
- **Dónde**: `src/core/trust.rs:524-534,608-611`; `src/core/app_store.rs:106-441` (qBittorrent `:360-362`); `src/core/dependencies.rs:40-117`.
- **Propuesta**: `WTD_REVOKE_WHOLECHAIN`, fijar SHA-256 en todo paquete versionado y thumbprint/emisor en los evergreen; quitar los mirrors comodín.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Revocación `WTD_REVOKE_WHOLECHAIN`; sin «SignPath Foundation». qBittorrent no trae firma Authenticode (PGP): se fijó el SHA-256 del instalador 5.1.4 publicado en SourceForge (TOFU, medido el 2026-11-24) y se quitó el firmante, que nunca coincidía. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-13"></a>
### SEC-13 · El menú contextual de HKLM apunta al .exe portable dondequiera que esté
- **Afecta**: Atacante local · **Severidad**: Media · **Origen**: security-auditor · **Evidencia**: derivado · **Estado**: Resuelto
- **Qué pasa**: el comando registrado es `current_exe()`; si vive en Descargas, cualquier proceso del usuario lo reemplaza o planta DLLs
  al lado. Cada «Extraer aquí» (visible para todos los usuarios) pide UAC para un binario sin firma.
- **Dónde**: `src/core/context_menu.rs:91-118`; `src/main.rs:304-306`.
- **Propuesta**: registrar solo si el exe está bajo Program Files con ACL de admin (o copiarlo ahí) y firmar el binario.
- **Cierre** (2026-11-24, rama `fix/auditoria`): El menú contextual solo se registra si el exe está en Program Files. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-14"></a>
### SEC-14 · Discord y Spotify se preparan en `C:\Users\Public\OtterSwiss_Staging`
- **Afecta**: Atacante local · **Severidad**: Media · **Origen**: security-auditor · **Evidencia**: derivado · **Estado**: Resuelto
- **Qué pasa**: carpeta pública, pre-creable o convertible en junction; la copia no se re-verifica (`File::open` por ruta) y el directorio
  es el primero en la búsqueda de DLL del instalador.
- **Dónde**: `src/core/app_store.rs:472-490,552-559,747-760,801-839`.
- **Escenario**: otro usuario del equipo cambia la copia o planta una DLL → ejecución como el usuario de escritorio (movimiento lateral).
- **Propuesta**: preparar en `%LOCALAPPDATA%` del usuario del token del shell y re-verificar la firma desde el handle de la copia.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Los instaladores sin elevación se preparan en `%LOCALAPPDATA%\Temp\OtterSwiss_<nonce>` del usuario del Explorador. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-15"></a>
### SEC-15 · La extracción no propaga el Mark-of-the-Web a los archivos extraídos
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: security-auditor, code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: solo se escribe `Zone.Identifier` sobre la carpeta destino, con `HostUrl=archive://extracted`.
- **Dónde**: `src/core/archiver.rs:165`.
- **Escenario**: un zip bajado de internet entrega ejecutables y documentos sin MOTW: salta SmartScreen y la Vista protegida de Office.
- **Propuesta**: leer el `Zone.Identifier` del archivo origen y copiarlo a cada archivo extraído.
- **Cierre** (2026-11-24, rama `fix/auditoria`): La extracción propaga el `Zone.Identifier` a cada archivo extraído. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-16"></a>
### SEC-16 · La compresión elevada lee archivos fuera del origen (junctions y symlinks en tar)
- **Afecta**: Atacante local · **Severidad**: Media · **Origen**: security-auditor, code-auditor · **Evidencia**: derivado · **Estado**: Resuelto
- **Qué pasa**: ZIP salta symlinks al listar pero hay carrera entre `read_dir` y `File::open`; TAR.GZ usa `append_dir_all`, que sigue enlaces.
- **Dónde**: `src/core/archiver.rs:714-716,731,812`; 7z (`:775`) sin revisar.
- **Escenario**: una junction en la carpeta a comprimir mete en el archivo (que queda en una carpeta del usuario) datos solo legibles por
  admin; una junction cíclica cuelga la compresión.
- **Propuesta**: `follow_symlinks(false)`, abrir con `OPEN_REPARSE_POINT` y validar la ruta final, o comprimir des-elevado.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `tar.follow_symlinks(false)` y archivos de origen abiertos sin seguir reparse points. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-17"></a>
### SEC-17 · Todo el programa corre como administrador aunque la mitad de las funciones no lo necesitan
- **Afecta**: Sistema, Usuario · **Severidad**: Media · **Origen**: design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: `requireAdministrator` en el manifiesto; visor de hardware, sensores, archivador y lista de apps no llaman
  `require_elevated`. Cada «Extraer aquí» abre UAC y extrae como admin; los tweaks HKCU caen en el perfil del admin si eleva otra cuenta.
- **Dónde**: `build.rs:12`; `src/core/context_menu.rs:24-56`; `src/core/registry.rs:266-270`.
- **Propuesta**: manifest `asInvoker` y un proceso auxiliar elevado solo para las acciones de sistema. Reduce la superficie de `SEC-08`,
  `SEC-13`, `SEC-16`, `SEC-19` y `SEC-20`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Decisión del autor (2026-11-24): separar un auxiliar elevado es un rediseño para una versión siguiente.
- **Cierre** (2026-11-26, rama `auditoria/buenas-practicas`, decisión del autor: se resuelve): manifiesto `asInvoker`. La app arranca con los permisos del usuario; los ajustes que cambian el sistema ya llamaban a `require_elevated` (optimizar, Debloater, DNS, tienda, runtimes, menú contextual, revertir) y se sumó a los de drivers (instalar de Windows Update, Catálogo y fabricante, quitar, exportar el Driver Store). Mientras no haya elevación, un aviso («Modo estándar») en todas las pestañas dice qué pide administrador y ofrece «Reabrir como administrador» (UAC, y cierra la ventana sin elevar). Así, «Extraer aquí» del menú contextual y los visores (hardware, sensores, archivador, lista de apps) ya no corren como administrador ni abren UAC. Descartado: un proceso auxiliar elevado con canal propio (tubería con nombre y protocolo de peticiones): añade una superficie nueva de escalada, y reabrir con UAC cumple lo que `SEC-08`, `SEC-13`, `SEC-16`, `SEC-19` y `SEC-20` pedían sin ella (el código que escribe en el sistema solo corre en el proceso que el usuario elevó). Verificado: `cargo test` (98 + 6), `clippy` y `fmt` en verde; el `.exe` compilado trae `asInvoker` y no `requireAdministrator`, y arranca sin elevar. No verificado aún: el aviso en pantalla y la reapertura elevada (UAC no se puede aceptar desde la sesión de pruebas).
- **Verificación final** (2026-11-26): «Reabrir como administrador» probado en la app: el usuario aceptó el UAC, abrió la copia elevada (sin el aviso de modo estándar) y la ventana sin elevar se cerró; quedó un solo proceso.

<a id="sec-18"></a>
### SEC-18 · La tienda instala versiones fijadas con vulnerabilidades conocidas
- **Afecta**: Usuario, Sistema · **Severidad**: Alta · **Origen**: design-challenger · **Evidencia**: observado (7-Zip), inferido (resto) · **Estado**: Resuelto
- **Qué pasa**: 7-Zip 24.09 es vulnerable a CVE-2025-11001/11002 (RCE por symlinks en ZIP, corregido en 25.00). Git 2.47.1 y
  Notepad++ 8.7.5 también están atrasados.
- **Dónde**: `src/core/app_store.rs:331-332,404,429`.
- **Propuesta**: actualizar pines y hashes y definir una revisión periódica; mostrar «versión fijada de AAAA-MM» en la UI.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Pines actualizados con SHA-256 de la API de GitHub: 7-Zip 26.06, Git 2.56.1, Notepad++ 8.9.9.1, OBS 33.0.3, Playnite 10.65. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-19"></a>
### SEC-19 · La persistencia de tema e idioma escribe como admin siguiendo junctions
- **Afecta**: Atacante local · **Severidad**: Baja · **Origen**: security-auditor · **Evidencia**: observado; explotación inferida · **Estado**: Resuelto
- **Qué pasa**: `std::fs::write` y `create_dir_all` sobre `%APPDATA%\OtterSwiss\{theme,lang}.json`.
- **Dónde**: `src/ui/theme.rs:55,74,77`; `src/ui/i18n.rs:32,51,54`.
- **Escenario**: junction a una carpeta del sistema → OtterSwiss elevado crea o trunca un archivo con contenido fijo (DoS).
- **Propuesta**: `atomic_write_new` con comprobación de reparse en el padre, o guardar en la carpeta de datos endurecida.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Tema e idioma se guardan con `safe_fs::write_file_inside`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-20"></a>
### SEC-20 · La exportación de especificaciones escribe en un Escritorio redirigible
- **Afecta**: Atacante local · **Severidad**: Baja · **Origen**: security-auditor · **Evidencia**: inferido · **Estado**: Resuelto
- **Dónde**: `src/ui/views/hardware_tab.rs:74-76`; `src/core/safe_fs.rs:156-198`.
- **Propuesta**: verificar la ruta canónica del padre o pedir la ruta con un diálogo de guardado.
- **Cierre** (2026-11-24, rama `fix/auditoria`): La exportación de especificaciones usa `safe_fs::write_file_inside`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-21"></a>
### SEC-21 · Lanzamiento de procesos frágil: Job asignado tarde y directorio actual heredado
- **Afecta**: Atacante local · **Severidad**: Baja · **Origen**: security-auditor, code-auditor · **Evidencia**: derivado · **Estado**: Resuelto
- **Qué pasa**: sin `CREATE_SUSPENDED`, los hijos tempranos escapan del Job; `lpCurrentDirectory = NULL` hereda el directorio de
  OtterSwiss (la carpeta del archivo, si vino del menú contextual) y lo mete en la búsqueda de DLL del instalador elevado.
- **Dónde**: `src/core/app_store.rs:851,864-869`; `src/core/dependencies.rs:337-339`; `src/core/uninstaller.rs:665-677,688-690`.
- **Propuesta**: `CREATE_SUSPENDED` → asignar → `ResumeThread`; directorio actual = staging o System32. Ver también `SYS-05`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `process::run_in_job`: proceso suspendido, Job asignado antes de reanudar y cwd explícito. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-22"></a>
### SEC-22 · `UninstallString` sin comillas se parte en el primer espacio y deja pasar UNC con `/`
- **Afecta**: Atacante local · **Severidad**: Baja · **Origen**: security-auditor · **Evidencia**: derivado · **Estado**: Resuelto
- **Dónde**: `src/core/uninstaller.rs:303-324,586`.
- **Propuesta**: `CommandLineToArgvW` y rechazar rutas UNC con cualquier separador.
- **Cierre** (2026-11-24, rama `fix/auditoria`): El ejecutable del desinstalador debe ser un archivo local absoluto; el corte sin comillas va tras «.exe» (test `separa_ejecutable_y_argumentos`). Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-23"></a>
### SEC-23 · El mutex global de respaldo se puede ocupar de antemano y colgar respaldo y rollback
- **Afecta**: Atacante local · **Severidad**: Baja · **Origen**: security-auditor · **Evidencia**: inferido · **Estado**: Resuelto
- **Dónde**: `src/core/backup.rs:13,111` (`Global\OtterSwiss_Backup_Lock`, DACL por defecto); `src/core/win_common.rs:241-252` (INFINITE).
- **Propuesta**: timeout y DACL de admin, o lock de archivo dentro de la carpeta endurecida.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `NamedMutex` con DACL solo-admin y espera de 60 s. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-24"></a>
### SEC-24 · El updater lee la respuesta de GitHub sin límite de tamaño
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: security-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/updater.rs:169-185`.
- **Propuesta**: cortar en ~1 MB. Se resuelve junto con `SEC-02`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): El JSON de GitHub se lee con un límite de 1 MB. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-25"></a>
### SEC-25 · Más instancias del patrón 1: borrados por ruta sin raíz en carpetas que puede controlar un atacante
- **Afecta**: Atacante local · **Severidad**: Baja · **Origen**: security-auditor · **Evidencia**: derivado · **Estado**: Resuelto
- **Dónde**: `src/core/safe_fs.rs:144,195`; `src/core/app_store.rs:727-769`; `src/core/dependencies.rs:295-365`; `src/core/backup.rs:224`.
- **Propuesta**: pasar siempre una raíz a `delete_verified_file`; se arregla con `SEC-01`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Revisados todos los `delete_verified_file`: los que quedan borran dentro de la carpeta de datos solo-admin (staging, Updates, respaldos) o con raíz explícita (`delete_verified_file_under`), y la validación es sobre el handle (SEC-01). Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-26"></a>
### SEC-26 · La extracción ZIP acepta `:` en los nombres (flujos ADS); 7z y tar los rechazan
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: security-auditor, code-auditor · **Evidencia**: observado; efecto inferido · **Estado**: Resuelto
- **Dónde**: `src/core/archiver.rs:63-91,371` frente a `:110`.
- **Propuesta**: validar con `sanitize_archive_rel_path` también en ZIP. Test: `validate_path_components("a:b")` → `Err`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): ZIP usa `sanitize_archive_rel_path`, que rechaza `:`; tests `saneo_rechaza_traversal_unidades_y_ads`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-27"></a>
### SEC-27 · `sevenz-rust` 0.6.1 está sin mantenimiento y tiene un path traversal sin parche
- **Afecta**: Desarrollador · **Severidad**: Baja · **Origen**: security-auditor (las dos áreas) · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: RUSTSEC-2026-0246 (sin mantenimiento) y RUSTSEC-2026-0245 (traversal en `decompress_impl`). No es alcanzable hoy:
  se usa `for_each_entries` con saneo propio. El resto de dependencias revisadas (zip 2.6.1, tar 0.4.46, tokio 1.54.1) no tiene
  advisories alcanzables; dioxus/wry/webview2-com sin advisories encontrados (no concluyente sin `cargo audit`).
- **Dónde**: `Cargo.toml`, `Cargo.lock`, `src/core/archiver.rs:413-437`.
- **Propuesta**: migrar a `sevenz-rust2` y correr `cargo audit` en CI.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Migrado a `sevenz-rust2` 0.25 (Apache-2.0, sin features por defecto: `compress` y `util`); `rust-version` sube a 1.93, la mínima que exige. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sec-28"></a>
### SEC-28 · Lecturas no alineadas de buffers como estructuras (comportamiento indefinido)
- **Afecta**: Desarrollador · **Severidad**: Baja · **Origen**: security-auditor, code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/win_common.rs:477,497`; `src/core/dns.rs:205,231`; `src/core/drivers.rs:104`; `src/core/specs.rs:321`; `src/core/services.rs:183`.
- **Propuesta**: `read_unaligned` o buffers alineados.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `win_common::AlignedBuf` en dns, drivers, services, sensors, specs y win_common. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.

<a id="sec-29"></a>
### SEC-29 · La lista blanca de relanzamiento elevado acepta `--apply-profile`, que ningún código maneja
- **Afecta**: Desarrollador, Sistema · **Severidad**: Baja · **Origen**: auditoría de buenas prácticas 24/11 (arquitectura) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: `ALLOWED_RELAUNCH_FLAGS` incluye `"--apply-profile"`, pero `main.rs` solo atiende `--extract`, `--compress-zip`,
  `--rollback`, `--install-context-menu` y `--uninstall-context-menu`. Hoy no tiene efecto, pero la lista blanca es la barrera de lo
  que se puede pedir con elevación: un flag permitido sin dueño es una puerta que alguien puede conectar sin revisar.
- **Dónde**: `src/core/elevation.rs:15`; `src/main.rs:291,303,435,444,449`.
- **Propuesta**: quitarlo de la lista. A futuro, un `enum CliCommand` único que usen `elevation`, `main.rs`, `context_menu` y la UI
  (`AR-12` en `docs/PRACTICAS.md`), para que un flag permitido y su manejador no puedan separarse.
- **Cierre** (2026-11-24, rama `auditoria/buenas-practicas`): `--apply-profile` fuera de `ALLOWED_RELAUNCH_FLAGS`. El enum único de flags queda en `AR-12`. Verificado: `cargo test` (37) y `clippy --all-targets -- -D warnings` en verde en Windows.

# Expedientes · Cambios al sistema y rollback (`SYS-`)


<a id="sys-01"></a>
### SYS-01 · Extraer borra entera y sin confirmar una carpeta destino que ya existe
- **Afecta**: Usuario · **Severidad**: Crítica · **Origen**: code-auditor, security-auditor · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: `finalize_staging_dir` hace `delete_tree_verified(dest_dir, parent, 16)` si el destino existe, y luego renombra el staging.
- **Dónde**: `src/core/archiver.rs:160-164`; `src/main.rs:30-46,265`; `src/ui/views/archiver.rs:31,57`.
- **Escenario**: «Extraer aquí» de `proyecto.zip` junto a una carpeta `proyecto\` editada la borra de forma permanente. En la vista,
  poner `C:\Users\X\Downloads` como destino borra toda Descargas. Si el borrado falla a mitad, el destino queda medio borrado.
- **Propuesta**: nunca sobrescribir: nombre único (`proyecto (2)`) o confirmación explícita. Test con archivo centinela.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `resolve_extract_destination` usa la carpeta hermana libre «nombre (2)» y `finalize_staging_dir` nunca borra el destino; test con centinela `destino_existente_usa_carpeta_hermana_y_conserva_el_centinela`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-02"></a>
### SYS-02 · Se ignora el código de salida del desinstalador y se ofrecen sus restos preseleccionados
- **Afecta**: Usuario · **Severidad**: Alta · **Origen**: code-auditor, design-challenger · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: `run_uninstaller` devuelve `Ok(exit_code)` con cualquier código y la vista trata `Ok(_)` como éxito: escanea restos y
  preselecciona todo, incluidas la carpeta de instalación y la entrada Uninstall. Muestra «desinstalado sin rastros» aunque fallara.
- **Dónde**: `src/core/uninstaller.rs:711-719,737-746`; `src/ui/views/uninstaller.rs:125-154`.
- **Escenario**: el usuario cancela el diálogo (MSI 1602) y un clic en «Eliminar» borra la carpeta del programa y su entrada en Apps.
- **Propuesta**: solo 0/3010/1641 son éxito; si no, error y nada de escaneo. Ofrecer carpeta y clave Uninstall solo si la clave desapareció.
- **Cierre** (2026-11-24, rama `fix/auditoria`): La vista trata como éxito solo 0, 3010 y 1641, no busca restos si falla y avisa si la app sigue registrada; test `codigos_de_salida_de_exito`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-03"></a>
### SYS-03 · La heurística de restos marca datos de otras apps, preseleccionados, sin papelera ni respaldo
- **Afecta**: Usuario · **Severidad**: Alta · **Origen**: code-auditor, design-challenger · **Evidencia**: derivado · **Estado**: Resuelto
- **Qué pasa**: `matches_any_token` usa `contains` con tokens de 4+ letras; si «no hay otra app del fabricante» se marca su carpeta
  entera; el `Publisher` crudo se compara contra el token saneado; las claves de HKLM se borran con `delete_subkey_all` sin exportar.
- **Dónde**: `src/core/uninstaller.rs:271-301,727-736,778-785,929,949-975,1137-1142`; `src/ui/views/uninstaller.rs:76-77,152-153,324`.
- **Escenario**: Firefox sin Thunderbird → `AppData\Roaming\Mozilla` (perfiles y contraseñas). «Python 3.11» → `Python312`, `%APPDATA%\Python`,
  `HKLM\Software\Python` de todas las versiones. `InstallLocation=D:\Games` → `Epic Games`, `Rockstar Games`. «Adobe» frente a «Adobe Inc.».
- **Propuesta**: preseleccionar solo coincidencias exactas; separar «datos de usuario» sin marcar; exportar `.reg` antes de borrar claves;
  avisar en el modal que es permanente. Tests de `build_app_tokens`/`matches_any_token` con estos casos.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Coincidencia exacta de tokens, `LeftoverItem.recommended` (solo lo seguro viene marcado) y claves exportadas a `RegBackups` antes de borrar; el modal avisa que es permanente. Tests `tokens_coinciden_solo_exactos`, `recomendados_excluyen_datos_de_usuario_y_fabricante`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-04"></a>
### SYS-04 · «Escanear rastros» sobre una app todavía instalada propone borrar su carpeta y su entrada Uninstall
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: code-auditor, design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/ui/views/uninstaller.rs:51-94`; `src/core/uninstaller.rs:738-746,873-893`.
- **Propuesta**: si la app sigue presente, excluir `InstallLocation` y la clave Uninstall.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `is_still_registered`: con la app instalada no se ofrecen su carpeta ni su entrada Uninstall. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.
- **Reabierto y cerrado** (2026-11-24, prueba como admin en Windows Sandbox): el primer arreglo solo omitía `InstallLocation`; el barrido de Program Files encontraba la misma carpeta por nombre y la ofrecía igual. Ahora, con la app registrada, se quita de los rastros cualquier ruta igual o dentro de su carpeta de instalación. Verificado con `tests/vm_sistema.rs` (paso «instalada: no se ofrece su carpeta»).


<a id="sys-05"></a>
### SYS-05 · El Job «kill on close» mata al desinstalador o instalador real cuando el lanzador sale
- **Afecta**: Usuario · **Severidad**: Alta · **Origen**: code-auditor · **Evidencia**: mecanismo observado; conducta de NSIS inferida · **Estado**: Resuelto
- **Qué pasa**: solo se espera `pi.hProcess`; al volver, el `JobObject` local se destruye y mata a todos los hijos.
- **Dónde**: `src/core/uninstaller.rs:605,688-693,719`; `src/core/win_common.rs:178`; `src/core/app_store.rs:792`; `src/core/dependencies.rs:301`.
- **Escenario**: un desinstalador NSIS se copia a %TEMP%, se relanza y el padre sale: el hijo muere, se devuelve `Ok(0)` y la app
  sigue instalada (y `SYS-02` ofrece borrar su carpeta). Igual con bootstrappers (Squirrel/Discord, Battle.net, WebView2).
- **Propuesta**: esperar a que el job quede vacío (`JOB_OBJECT_MSG_ACTIVE_PROCESS_ZERO`), no solo al proceso inicial.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `run_in_job` espera a que el Job quede vacío, no solo al proceso lanzador. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-06"></a>
### SYS-06 · Un respaldo corrupto o ilegible se reinicia en silencio y se pierde el estado original (motor, DNS, Debloater)
- **Afecta**: Sistema · **Severidad**: Alta · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: `load_or_init_unlocked` traga el error de lectura o parseo con `if let Ok` y empieza un documento vacío; la siguiente
  aplicación guarda como «original» los valores ya optimizados. El mismo patrón en DNS y Debloater.
- **Dónde**: `src/core/backup.rs:229-238` (usado en `:160,191,214`); `src/core/dns.rs:481-494`; `src/core/debloater.rs:813-826`.
- **Escenario**: respaldo bloqueado por un antivirus, de más de 2 MB o de otra versión → el estado de fábrica desaparece para siempre.
- **Propuesta**: si el archivo existe y no se puede leer, abortar con error y no tocarlo. Test con archivo corrupto.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Un respaldo existente que no se puede leer aborta (motor, DNS, Debloater); nunca se reinicia vacío. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-07"></a>
### SYS-07 · «Restaurar DNS» nunca devuelve el IPv6 a automático
- **Afecta**: Sistema · **Severidad**: Alta · **Origen**: code-auditor, design-challenger, security-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: al aplicar siempre se fija IPv6; el respaldo de un adaptador DHCP guarda `""`, y al restaurar `apply_interface_dns_typed`
  se salta IPv6 cuando `ipv6_csv` está vacío. La UI dice «Restored N NIC(s)».
- **Dónde**: `src/ui/views/dns.rs:78`; `src/core/dns.rs:279-303,519-539`.
- **Propuesta**: al restaurar, escribir IPv6 vacío explícitamente. Test: restaurar `{v4:"", v6:""}` emite dos llamadas.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Restaurar DNS devuelve IPv4 e IPv6 (vacío = automático). Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-08"></a>
### SYS-08 · Un adaptador que ya no existe bloquea para siempre la restauración de DNS
- **Afecta**: Sistema · **Severidad**: Media · **Origen**: code-auditor · **Evidencia**: observado (fallo de la API inferido) · **Estado**: Resuelto
- **Dónde**: `src/core/dns.rs:464-475` (`?` dentro del bucle).
- **Propuesta**: restaurar el resto, reportar el adaptador ausente y quitarlo del respaldo.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Los adaptadores que ya no existen se omiten y el respaldo conserva solo los pendientes. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-09"></a>
### SYS-09 · Si falla la lectura del DNS previo, se guarda como «DHCP»
- **Afecta**: Sistema · **Severidad**: Media · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/dns.rs:286-302,433-434` (`.ok()…unwrap_or_default()`); solo se lee `NameServer` del registro.
- **Propuesta**: `capture` devuelve `Err` si la lectura falla; leer también la configuración IPv6.
- **Cierre** (2026-11-24, rama `fix/auditoria`): La captura del DNS previo es estricta: si falla, no se aplica. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-10"></a>
### SYS-10 · «Revertir» del Debloater cuenta como revertido lo que falló y borra el respaldo siempre
- **Afecta**: Sistema · **Severidad**: Alta · **Origen**: code-auditor, design-challenger · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: `let _ = set_value/delete_value`, `restored += 1` con solo abrir la clave, y `delete_verified_file(&backup_file)` incondicional.
  La UI promete «Ajustes Anti-Publicidad (Reversibles)».
- **Dónde**: `src/core/debloater.rs:919-931`; `src/ui/views/debloater.rs:164-169,197`.
- **Propuesta**: propagar errores y conservar el respaldo si algo falla. Se arregla junto con `SEC-03`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Revertir del Debloater propaga errores y conserva el respaldo si algo falla; la vista muestra el error. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-11"></a>
### SYS-11 · El respaldo del Debloater pierde valores originales que no son DWORD o que no se pudieron leer
- **Afecta**: Sistema · **Severidad**: Media · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: `get_value::<u32>().ok()` convierte REG_SZ, QWORD o un error en «no existía»; al revertir, el valor se borra.
- **Dónde**: `src/core/debloater.rs:847-857,925`.
- **Propuesta**: guardar bytes y tipo como hace `registry.rs`, y distinguir `NotFound` de otros errores.
- **Cierre** (2026-11-24, rama `fix/auditoria`): El respaldo del Debloater guarda tipo y bytes exactos (compatible con el formato viejo). Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-12"></a>
### SYS-12 · El rollback borra el respaldo aunque haya ítems omitidos, y un `apply` fallido cuenta como «modificado por el usuario»
- **Afecta**: Sistema · **Severidad**: Media · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/engine.rs:566,574-579`; `src/core/registry.rs:396-401`; la UI siempre pasa `force=false` (`src/ui/views/dashboard.rs:135`).
- **Propuesta**: conservar el respaldo con `skipped_user_modified > 0` y ofrecer «forzar» en la UI.
- **Cierre** (2026-11-24, rama `fix/auditoria`): El rollback conserva el respaldo si hubo ítems omitidos; la UI lo dice. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-13"></a>
### SYS-13 · Desinstalar OtterSwiss no revierte nada; `uninstall_self` es código muerto y además está mal
- **Afecta**: Sistema · **Severidad**: Alta · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: el instalador solo llama `--uninstall-context-menu`; quedan registro, servicios, energía, DNS y Debloater modificados.
  `--rollback` descarta el resultado. `uninstall_self` (sin llamadores) borraría los datos aunque el rollback tenga fallos, no revierte
  DNS ni Debloater, y falla si no existe `backup.json`.
- **Dónde**: `otterswiss.iss:52-53`; `src/core/uninstaller.rs:1246-1258`; `src/main.rs:295-301`; `src/core/engine.rs:507-511,583`.
- **Propuesta**: decidir si desinstalar revierte; si sí, un rollback único (motor + DNS + Debloater) que no borre datos con fallos.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `UninstallerManager::revert_all_changes` (motor + DNS + Debloater) en `--rollback`, llamado por `otterswiss.iss` al desinstalar; `uninstall_self` eliminado. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-14"></a>
### SYS-14 · El rollback borra una clave «creada» junto con los valores que otros escribieron después
- **Afecta**: Sistema · **Severidad**: Media · **Origen**: code-auditor · **Evidencia**: derivado · **Estado**: Resuelto
- **Dónde**: `src/core/registry.rs:443-445` (`let _ = root.delete_subkey`).
- **Propuesta**: borrar solo el valor propio y la clave solo si quedó vacía.
- **Cierre** (2026-11-24, rama `fix/auditoria`): La clave creada solo se borra si quedó vacía. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-15"></a>
### SYS-15 · El rollback de energía pisa el plan que el usuario eligió después
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/power.rs:231-249` (ignora `force`; GUID inválido cae a Equilibrado sin aviso).
- **Propuesta**: tratar el plan como los demás ítems: omitir si el usuario lo cambió.
- **Cierre** (2026-11-24, rama `fix/auditoria`): El rollback de energía respeta el plan elegido después por el usuario (salvo `force`). Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-16"></a>
### SYS-16 · Una segunda optimización con otro perfil no cambia el plan de energía pero informa «Aplicado»
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/power.rs:155-168`; `src/core/engine.rs:442-452`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Si ya hay un plan de OtterSwiss activo, el paso se omite y lo dice. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-17"></a>
### SYS-17 · El servicio queda deshabilitado aunque el paso diga «Error»
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: StartType se pone en DISABLED antes de detener; si la detención agota los 12 s, el paso se muestra fallido.
- **Dónde**: `src/core/services.rs:107-110`; `src/core/engine.rs:384-395`.
- **Propuesta**: reportar «aplicado parcialmente».
- **Cierre** (2026-11-24, rama `fix/auditoria`): `ServiceOpOutcome::AppliedPendingStop`: deshabilitado pero sin detener se informa como tal. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-18"></a>
### SYS-18 · «Automático (inicio retrasado)» vuelve como «Automático» si falla `QueryServiceConfig2W`
- **Afecta**: Sistema · **Severidad**: Baja · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/services.rs:190-204`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Error si no se puede leer el inicio retrasado. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-19"></a>
### SYS-19 · Los portátiles de gama media reciben el plan Alto Rendimiento
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: con 4+ hilos y 7+ GB el perfil es MidRange, que usa `GUID_HIGH_PERFORMANCE` sin mirar la batería (solo HighEnd lo hace).
  La UI dice «Selecciona el plan óptimo según PC o portátil.»
- **Dónde**: `src/core/win_common.rs:331-336`; `src/core/engine.rs:404`; `src/ui/views/dashboard.rs:273`.
- **Propuesta**: con batería, siempre Equilibrado.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Portátil de gama media → plan Equilibrado. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-20"></a>
### SYS-20 · El Debloater elimina para todos los usuarios, sin confirmación, con Outlook, To Do y Enlace Móvil preseleccionados
- **Afecta**: Usuario, Sistema · **Severidad**: Alta · **Origen**: design-challenger, code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: `Remove-AppxPackage -AllUsers` + `Remove-AppxProvisionedPackage -Online`, sin respaldo ni ruta de reinstalación;
  «Aplicar (N)» ejecuta sin modal; 25 entradas `default_selected: true`; la `description` de cada app nunca se muestra.
- **Dónde**: `src/core/debloater.rs:213-218,718,735`; `src/ui/views/debloater.rs:15-33,77-152,206-217,378-379`.
- **Propuesta**: modal con la lista y «se reinstala desde Microsoft Store»; quitar de la preselección apps de uso real (Outlook, To Do,
  Enlace Móvil, Teams); mostrar la descripción.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Confirmación con la lista concreta y aviso de «todos los usuarios / se reinstala desde Microsoft Store»; Outlook, To Do, Enlace Móvil y Teams desmarcadas; se muestra la descripción. Test `apps_de_uso_real_no_vienen_marcadas`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-21"></a>
### SYS-21 · Borrar claves HKLM de 32 bits con un handle `KEY_WRITE` falla siempre
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: code-auditor · **Evidencia**: inferido (según la doc de `RegDeleteTree`) · **Estado**: Resuelto
- **Dónde**: `src/core/uninstaller.rs:1126-1137`.
- **Propuesta**: abrir con `DELETE | KEY_ENUMERATE_SUB_KEYS | KEY_QUERY_VALUE`. Test de integración con una clave WOW6432Node propia.
- **Cierre** (2026-11-24, rama `fix/auditoria`): El padre se abre con `KEY_ALL_ACCESS` para borrar claves de 32 bits. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-22"></a>
### SYS-22 · Cancelar o fallar al comprimir deja un archivo truncado en el destino
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: code-auditor · **Evidencia**: observado (7z inferido) · **Estado**: Resuelto
- **Qué pasa**: el .zip/.tar.gz parcial se queda y el reintento falla con «ya existe»; 7z ignora `cancel`.
- **Dónde**: `src/core/archiver.rs:666,676,694,735,775,798`; `src/core/safe_fs.rs:134`.
- **Propuesta**: escribir a temporal y renombrar al terminar; borrar el temporal al cancelar.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Compresión a `.partial` y renombre al final; cancelar o fallar no deja archivo truncado. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-23"></a>
### SYS-23 · El limpiador vacía Prefetch y `SoftwareDistribution\Download` con Windows Update activo
- **Afecta**: Sistema · **Severidad**: Media · **Origen**: design-challenger · **Evidencia**: inferido · **Estado**: Resuelto
- **Qué pasa**: vaciar Prefetch ralentiza los próximos arranques; limpiar Download sin detener `wuauserv`/BITS puede romper una actualización en curso.
- **Dónde**: `src/core/cleaner.rs:250-255`.
- **Propuesta**: quitar Prefetch; limpiar Download solo con los servicios detenidos.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Prefetch fuera; Windows Update solo con `wuauserv` y `BITS` detenidos, y la vista muestra el motivo si se omite. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="sys-24"></a>
### SYS-24 · Con elevación «sobre el hombro», los tweaks de HKCU se aplican al perfil del administrador
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: code-auditor, design-challenger · **Evidencia**: inferido · **Estado**: Resuelto
- **Dónde**: `src/core/registry.rs:266-270`; `src/core/debloater.rs:838-841`.
- **Propuesta**: aplicar HKCU con el token del shell o avisar. Se resuelve con `SEC-17`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Depende de `SEC-17` (diferido por decisión del autor).
- **Cierre** (2026-11-26, rama `auditoria/buenas-practicas`): se aplicó la mitad de «avisar» de la propuesta y se descartó «aplicar HKCU con el token del shell», que exige el auxiliar elevado descartado en `SEC-17`. `elevation::shell_user_differs` compara la cuenta del proceso con la del dueño de la ventana del escritorio (`GetShellWindow`) y `RegLocation::ensure_writable` rechaza toda escritura en HKCU (ajustes del perfil, restauración, Debloater, respaldos) si difieren, con un texto que pide abrir la app con la propia cuenta de administrador; sin poder saberlo, no bloquea. Test: en la sesión normal ambas cuentas coinciden (si diera lo contrario, se bloquearían todos los ajustes de usuario). No verificado: el caso «otra cuenta» (UAC con las credenciales de un administrador distinto) no se probó; va a la VM con dos cuentas si se prepara.

# Expedientes · Manejo de errores y procesos (`ERR-`)
- **Verificación final** (2026-11-26): en una VM de Hyper-V, con el escritorio de `otter` y OtterSwiss elevado como `otter2` (`paso_9b_otra_cuenta` de `tests/vm_sistema.rs`): el ajuste de HKCU del Debloater se rechaza con el aviso de otra cuenta y HKCU queda igual.

<a id="err-01"></a>
### ERR-01 · El Debloater puede bloquearse si PowerShell escribe mucha salida
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: Revisión manual · **Evidencia**: derivado · **Estado**: Resuelto
- **Qué pasa**: `run_ps_cancellable` usa `Stdio::piped()` y solo lee al terminar; con más de ~4 KB PowerShell se bloquea, se agota el
  timeout, se mata el proceso (posible paquete a medias) y se reporta «Tiempo límite excedido».
- **Dónde**: `src/core/debloater.rs:510-560`.
- **Propuesta**: leer los pipes en hilos mientras se espera.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `run_ps` lee stdout y stderr en hilos mientras PowerShell corre. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="err-02"></a>
### ERR-02 · Las versiones pre-release no se detectan como nuevas
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: Revisión manual · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/updater.rs:80-91` (`3.5.2-rc1` → `(3,5,0)`).
- **Propuesta**: semver, o cortar en `-`/`+` antes de parsear.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Semver con pre-release; tests `compara_versiones_semver`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="err-03"></a>
### ERR-03 · Si falla un respaldo a mitad de la optimización, se aborta y se pierde el informe de lo ya aplicado
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/engine.rs:270-271,358-359,439-440`; `src/ui/views/dashboard.rs:101`.
- **Propuesta**: devolver el informe parcial con el error. Además, el texto «Transaccional con rollback seguro» no es cierto (ver `UI-01`).
- **Cierre** (2026-11-24, rama `fix/auditoria`): Si un respaldo falla a mitad, se detiene y devuelve el informe parcial. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="err-04"></a>
### ERR-04 · Leer el respaldo para encontrar planes de energía creados traga errores y duplica esquemas
- **Afecta**: Sistema · **Severidad**: Baja · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/engine.rs:418-429`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Leer planes creados propaga errores y se descarta el esquema no usado. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="err-05"></a>
### ERR-05 · El escaneo del Debloater convierte un fallo de PowerShell en «nada instalado»
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/debloater.rs:587-601,616-630`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): el escaneo exige elevación (sin ella `Get-AppxPackage -AllUsers` fallaba en silencio por `-ErrorAction SilentlyContinue` y decía «0 detectadas»; visto al recorrer la app). Comprobado: sin admin la vista muestra el error. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="err-06"></a>
### ERR-06 · El Debloater informa «Eliminada y desaprovisionada» cuando solo se quitó para el usuario actual
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/debloater.rs:718,747-752`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Informa «solo para el usuario actual» cuando corresponde. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="err-07"></a>
### ERR-07 · La papelera viene marcada por defecto y su «espacio liberado» se cuenta antes de vaciarla
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: code-auditor, design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: `bytes_freed` sale de `SHQueryRecycleBinW` antes de `SHEmptyRecycleBinW(SHERB_NOCONFIRMATION)`; si falla, la vista no
  muestra el error y suma los MB en verde. `clean_recycle` empieza en `true` y el modal no avisa que es permanente; el modo «> 24h» no aplica.
- **Dónde**: `src/core/cleaner.rs:206-220`; `src/ui/views/cleaner.rs:28,79-80,101-102,213,240`.
- **Propuesta**: papelera desmarcada; volver a consultar tras vaciar; avisar en el modal.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Papelera: bytes = antes − después; desmarcada por defecto, rotulada «(permanente)» y con aviso en la confirmación. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="err-08"></a>
### ERR-08 · El staging de extracción queda huérfano: la limpieza corta a 16 niveles y traga el error
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: code-auditor · **Evidencia**: observado; cierre de la mini-ventana inferido · **Estado**: Resuelto
- **Dónde**: `src/core/archiver.rs:395,399,475,486,590,594`; `src/main.rs:200-203`.
- **Propuesta**: limitar la profundidad al extraer igual que al limpiar; limpiar también en los `?`; no cerrar la mini-ventana hasta limpiar.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Profundidad máxima 48 en extracción y limpieza con el mismo límite; test `saneo_limita_la_profundidad`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="err-09"></a>
### ERR-09 · La tienda compara versiones como texto y por un prefijo laxo: ofrece downgrades y apps equivocadas
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: con 7-Zip 25.x instalado aparece «Actualizar» a 24.09; el prefijo «Git » coincide con «Git LFS».
- **Dónde**: `src/core/app_store.rs:617-635`; `src/ui/views/uninstaller.rs:498,513-536`.
- **Propuesta**: comparar versiones numéricamente e identificar apps por clave exacta.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `display_name_matches` + `parse_numeric_version`; tests en `app_store.rs`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="err-10"></a>
### ERR-10 · El contador «N eliminados» incluye lo que no existía y los bytes salen del escaneo
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/uninstaller.rs:1069-1071,1082,1089-1091,1147-1149,1180-1182`; `src/ui/views/uninstaller.rs:241`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Lo inexistente no cuenta como eliminado; la vista muestra también los fallidos. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="err-11"></a>
### ERR-11 · Los fallos de `assign` o de la espera dejan el proceso vivo y el instalador en staging
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/app_store.rs:867-869,879-891`; `src/core/dependencies.rs:337-356`; `src/core/uninstaller.rs:688-690`.
- **Qué pasa**: `WAIT_FAILED` gira 300 s en app_store y en dependencies termina en «código 259» con el proceso vivo.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `run_in_job` termina el Job en timeout o cancelación. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="err-12"></a>
### ERR-12 · Parsing de SMBIOS frágil: posible pánico y offsets equivocados
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: code-auditor · **Evidencia**: derivado (especificación SMBIOS) · **Estado**: Resuelto
- **Qué pasa**: `&raw[8..written]` entra en pánico si `written` supera el buffer; el voltaje se lee en 0x28 (Memory Technology, no el
  configurado en 0x26); la velocidad prioriza la nominal sobre la configurada; un módulo de 512 MB se muestra como «0 GB».
- **Dónde**: `src/core/specs.rs:430-439,597-607`; `src/ui/views/hardware_tab.rs:181`.

<a id="err-13"></a>
### ERR-13 · Sin WebView2 la app se cierra con un `panic` en lugar de avisar
- **Afecta**: Usuario · **Severidad**: Alta · **Origen**: Prueba en Windows Sandbox 24/11 · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: Dioxus desktop crea la ventana con WebView2. Si el runtime no está instalado, `dioxus-desktop` hace `unwrap` sobre el
  error (`webview.rs:503`, HRESULT `0x80070002`) y el proceso termina sin ventana ni mensaje. La app ya sabe detectar e instalar
  WebView2 (`DependencyManager::is_webview2_installed`, `install_runtime("webview2")`), pero eso solo se ofrece dentro de la interfaz,
  que nunca llega a abrirse.
- **Dónde**: `src/main.rs` (`dioxus::LaunchBuilder::desktop()` sin comprobación previa); `src/core/dependencies.rs:111,135`.
- **Propuesta**: antes de lanzar Dioxus, comprobar WebView2; si falta, mostrar un `MessageBoxW` nativo que explique el problema y
  ofrezca instalarlo con el instalador verificado de `dependencies.rs`, y relanzar al terminar.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `main.rs` comprueba WebView2 antes de lanzar Dioxus y, si falta, muestra un `MessageBoxW` nativo que ofrece instalarlo con `install_runtime("webview2")`; si la instalación falla lo dice con el código en hexadecimal (`ProcessExit::code_display`). `is_webview2_installed` pregunta al cargador oficial (`GetAvailableCoreWebView2BrowserVersionString` vía `webview2-com`, ya presente en el árbol): el registro daba un falso «instalado» con restos de una instalación rota. Un hook de `panic` muestra cualquier otro error en un cuadro nativo. Verificado en Windows Sandbox: sin WebView2 aparece «Falta WebView2» con Sí/No y, al fallar la instalación (EdgeUpdate `0x80040902`, limitación del Sandbox), el error se explica; `cargo test` (37) y `clippy --all-targets -- -D warnings` en verde.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Buffer SMBIOS acotado a lo reservado, voltaje leído en 0x26, velocidad configurada antes que la nominal y módulos < 1 GB en MB. Tests `voltaje_configurado_en_0x26`, `estructura_truncada_no_entra_en_panico`, `capacidad_de_modulos_pequenos`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.

<a id="err-14"></a>
### ERR-14 · `build.rs` ignora el fallo al incrustar el manifiesto y el `.exe` puede salir sin `requireAdministrator`
- **Afecta**: Usuario, Desarrollador · **Severidad**: Media · **Origen**: auditoría de buenas prácticas 24/11 (herramientas) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: `let _ = res.compile_for("otter_swiss");` descarta el error. Si falta `rc.exe` o el SDK de Windows, el build termina
  bien pero el ejecutable sale sin manifiesto (`requireAdministrator`, `supportedOS`) ni icono, y el problema solo aparece al usarlo:
  las acciones de sistema fallan con acceso denegado.
- **Dónde**: `build.rs:25`.
- **Propuesta**: `res.compile_for("otter_swiss").expect("no se pudo incrustar el manifiesto y el icono")`; en un `build.rs` el
  `panic` aborta el build, que es lo correcto.
- **Cierre** (2026-11-24, rama `auditoria/buenas-practicas`): `compile_for(...).expect(...)`: si no se puede incrustar el recurso, el build falla. Verificado: `cargo test` (37) y `clippy --all-targets -- -D warnings` en verde en Windows.

# Expedientes · Concurrencia (`CON-`)


<a id="con-01"></a>
### CON-01 · `NamedMutex` trata `WAIT_ABANDONED` como error y deja el mutex tomado
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: code-auditor (las dos áreas) · **Evidencia**: observado; disparo inferido · **Estado**: Resuelto
- **Dónde**: `src/core/win_common.rs:226-233,251-255`.
- **Propuesta**: `WAIT_ABANDONED` = adquirido con aviso.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `WAIT_ABANDONED` se trata como adquirido. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="con-02"></a>
### CON-02 · Las tareas siguen al cambiar de pestaña: se pierde el resultado y se puede lanzar una segunda en paralelo
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: code-auditor, design-challenger · **Evidencia**: derivado · **Estado**: Resuelto
- **Dónde**: `src/ui/mod.rs:549-566`; `src/ui/views/archiver.rs:25,54-76`; `src/ui/views/cleaner.rs:31,53-63`; dashboard y debloater.
- **Propuesta**: estado de trabajo en curso global (o en core, con lock por destino) y resultados que sobrevivan al desmontaje.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Las pestañas con tareas se montan al visitarlas y siguen vivas ocultas (`KEEP_ALIVE_TABS` en `ui/mod.rs`): la tarea en curso conserva su resultado y su botón sigue deshabilitado. Sensores se desmonta para no sondear. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.

# Expedientes · Arquitectura y repositorio (`ARQ-`)


<a id="arq-01"></a>
### ARQ-01 · `.cargo/config.toml` expone el usuario de Windows del autor y sigue en el historial
- **Afecta**: Desarrollador · **Severidad**: Baja · **Origen**: Revisión manual, security-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: `C:\Users\Bran\...` en `--remap-path-prefix`; el archivo está en `.gitignore` pero ya entró en `3d9b30b`.
- **Propuesta**: config local fuera del repo o variable de entorno en CI; para borrarlo del historial habría que reescribirlo (decisión del autor).
- **Cierre** (2026-11-24, rama `fix/auditoria`): Fuera del índice (`git rm --cached`) y en `.gitignore`. Sigue en el historial publicado: reescribirlo no se hace (decisión del autor). Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="arq-02"></a>
### ARQ-02 · El changelog se llama `# Changelog — OtterSwiss.txt` y está desactualizado
- **Afecta**: Desarrollador · **Severidad**: Baja · **Origen**: Revisión manual · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: el nombre incluye `#` y guion largo; llega a 3.1.0 y la versión es 3.5.1.
- **Propuesta**: `CHANGELOG.md` con 3.2–3.5.1.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Renombrado a `CHANGELOG.md` con 3.5.0, 3.5.1 y «Sin publicar». Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="arq-03"></a>
### ARQ-03 · `drivers.rs` es código muerto y devuelve siempre `None` en versión y fecha
- **Afecta**: Desarrollador · **Severidad**: Baja · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/drivers.rs:15,54`; sin uso fuera del módulo.
- **Cierre** (2026-11-25, fusión de v4.2.0 en `4767abf`): el compañero completó `drivers.rs` (pestaña Drivers). El código nuevo se auditó aparte: `SEC-30`…`SEC-37`, `SYS-25`…`SYS-27`, `ERR-15`…`ERR-24`, `CON-03`, `UI-19`…`UI-22`, `ARQ-05`, `TST-02`.

<a id="arq-04"></a>
### ARQ-04 · En un Windows limpio `otter_swiss.exe` no abre: falta `VCRUNTIME140_1.dll`
- **Afecta**: Usuario · **Severidad**: Crítica · **Origen**: Prueba en Windows Sandbox 24/11 · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: el binario se enlaza con el CRT dinámico de MSVC y depende del Visual C++ Redistributable. Windows no lo trae de
  serie, así que en un equipo sin él el sistema muestra «no se encontró VCRUNTIME140_1.dll» y la app no arranca. El instalador
  (`otterswiss.iss`) solo copia el `.exe`, y la app se anuncia como portable.
- **Dónde**: `Cargo.toml` / `.cargo` (sin `target-feature=+crt-static`); `otterswiss.iss:41-42`.
- **Propuesta**: compilar con CRT estático (el `.exe` no depende de ninguna DLL de VC y sirve también portable) o incluir y
  ejecutar `vc_redist.x64.exe` en el instalador. Decide el autor.
- **Cierre** (2026-11-24, rama `fix/auditoria`): decisión del autor, CRT estático. `.cargo/config.toml` vuelve a versionarse solo con `target-feature=+crt-static` para `x86_64-pc-windows-msvc` (las rutas propias de `--remap-path-prefix`, ARQ-01, van en el `~/.cargo/config.toml` de cada equipo). `dumpbin /dependents` del release ya no lista `VCRUNTIME140*.dll` ni `ucrtbase.dll`; el `.exe` pesa 9,2 MB. Verificado en Windows Sandbox sin ninguna DLL de VC: `--uninstall-context-menu` sale con 0 y la app abre.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Decisión del autor (2026-11-24): se usará para actualizar drivers desde la app.

# Expedientes · Interfaz (`UI-`)


<a id="ui-01"></a>
### UI-01 · «Rollback Completado» y los informes de aplicación ocultan fallos, omisiones y advertencias
- **Afecta**: Usuario · **Severidad**: Alta · **Origen**: code-auditor, design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: la tarjeta solo muestra contadores verdes y nunca `failed_items`, `skipped_user_modified` ni `backup_deleted`; las
  `warnings` de la aplicación tampoco. El subtítulo «Transaccional con rollback seguro» / «Transactional with full rollback» no se cumple.
- **Dónde**: `src/ui/views/dashboard.rs:187-188,324-365`; `src/core/engine.rs:78-85`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): El rollback muestra restaurados, conservados, con error y si se borró el respaldo; el informe de aplicación muestra fallos y advertencias; sin «Transaccional». Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="ui-02"></a>
### UI-02 · Banners de «OK» en verde aunque haya errores, y estados de éxito falsos
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: Debloater «OK — Apps: {} | Reg: {} | Err: {}» con `badge-success` y sin `item.message`; tienda «OK: {} | Error: {}»;
  apps que nunca estuvieron instaladas salen como «Eliminada»; «desinstalado sin rastros» tras un fallo (`SYS-02`).
- **Dónde**: `src/ui/views/debloater.rs:138-141,287,306,383-390`; `src/ui/mod.rs:238`; `src/ui/views/uninstaller.rs:146-150`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Componente `StatusBanner` con tono según el resultado (desinstalador, Debloater, tienda, limpiador, DNS); «No instalada» en vez de «Eliminada»; test `tono_del_aviso_sale_del_informe`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="ui-03"></a>
### UI-03 · Cancelar el Debloater oculta las apps que ya se eliminaron
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: code-auditor, design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/debloater.rs:687-689,722-723`; `src/ui/views/debloater.rs:148`.
- **Propuesta**: devolver el informe parcial junto con `Cancelled` y re-escanear.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Cancelar devuelve el informe parcial (`report.cancelled`), la vista lo muestra en amarillo y re-escanea. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="ui-04"></a>
### UI-04 · El modal del updater se queda bloqueado si falla el lanzamiento del instalador
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/ui/mod.rs:325,340,529-540` (`let _ = launch_installer_and_exit`; el bucle de sondeo nunca termina).
- **Cierre** (2026-11-24, rama `fix/auditoria`): Si el instalador no se lanza, el modal muestra el error y se desbloquea. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="ui-05"></a>
### UI-05 · Trabajo bloqueante en el hilo de UI (arranque, pestañas, salida de Sensores)
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: code-auditor (las dos áreas) · **Evidencia**: observado; duración inferida · **Estado**: Resuelto
- **Dónde**: `src/ui/mod.rs:74-80,250`; `src/ui/views/dashboard.rs:22`; `src/ui/views/dns.rs:19,113,143`; `src/ui/views/tools.rs:23`;
  `src/ui/views/uninstaller.rs:170`; `src/core/sensors.rs:970-975` (el `Drop` hace `join` de un `poll_all` WMI de hasta ~38 s).
- **Cierre** (2026-11-24, rama `fix/auditoria`): Inventario de apps, hardware del Dashboard, adaptadores DNS y estado de la tienda se cargan con `spawn_blocking`; `SensorMonitor` ya no hace `join` al destruirse. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="ui-06"></a>
### UI-06 · Hardware se queda en «Analizando...» para siempre ante un fallo parcial
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: code-auditor, design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/core/specs.rs:158-163`; `src/ui/mod.rs:256-260`; `src/ui/views/hardware_tab.rs:23-31`.
- **Propuesta**: devolver lo que sí se pudo leer y mostrar el error.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `collect_system_specs` devuelve lo que pudo leer con `warnings`; Hardware muestra el aviso o un estado de error. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="ui-07"></a>
### UI-07 · Faltan estados de vacío y error en DNS, y «Restaurar DNS» está activo sin respaldo
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/ui/views/dns.rs:19` (`unwrap_or_default`).
- **Cierre** (2026-11-24, rama `fix/auditoria`): DNS con estados cargando, vacío y error; «Restaurar» solo si `has_backup`. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="ui-08"></a>
### UI-08 · Contraste por debajo de WCAG AA en cinco de seis temas
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: design-challenger · **Evidencia**: derivado (cuentas con los tokens de `assets/main.css:18-101`) · **Estado**: Resuelto
- **Qué pasa**: blanco sobre `--accent`: Cyberpunk 1.77, Nord 2.00, Emerald 2.54, Crimson 3.67, Dark 3.68 (Light 5.17 pasa). Blanco sobre
  `--danger`: Emerald 2.77, Crimson 2.69, Cyberpunk 3.62, Dark 3.76, Nord 4.09. Light: badge-warning 2.84, badge-success 3.26. Los
  tintes de badges usan RGB fijos (`main.css:222-224`).
- **Propuesta**: tokens `--on-accent` y `--on-danger` por tema.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Tokens `--on-accent`, `--on-danger` y `--*-text` por tema, calculados ≥ 4.5:1 (WCAG AA); insignias con `color-mix`. Contraste medido por fórmula y revisado en la app en los temas oscuro y claro. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="ui-09"></a>
### UI-09 · Sin `:focus-visible` y modales sin `role="dialog"`, foco atrapado ni Escape
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `assets/main.css` (ninguna regla `:focus-visible`); los cinco modales (update, reinicio, limpieza, rastros, RAM).
- **Cierre** (2026-11-24, rama `fix/auditoria`): Componentes `Modal`/`ConfirmDialog` con `role="dialog"`, `aria-modal`, foco inicial, Escape y foco atrapado (script en `main.rs`); `:focus-visible` global. Los seis modales los usan. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="ui-10"></a>
### UI-10 · 102 líneas con px, hex o `rgba()` sueltos en `src/ui/`, prohibidos por la regla de temas
- **Afecta**: Desarrollador · **Severidad**: Baja · **Origen**: design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: hardware_tab 32, uninstaller 14, tools 13, dashboard 10, mod.rs 9, archiver 8, debloater 8; además
  `body { background: #0f111a !important }` hace parpadear el tema claro.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Espaciados y tipografía pasados a tokens; quedan solo bordes de 1px, radios de pastilla y tres anchos de layout (`minmax(210px)`, `min-width: 240px`, `height: 40px` de la mini ventana). El fondo inicial sale del tema guardado (`with_background_color`). Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="ui-11"></a>
### UI-11 · Textos de core sin traducir y mezcla de idiomas
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: en inglés salen en español las etiquetas de tweaks, categorías del limpiador y de restos, nombres del Debloater, el
  menú contextual y todos los `CoreError`. En español salen en inglés «Restored {} NIC(s)», «No active physical adapters», «Thread error».
- **Dónde**: `src/ui/i18n.rs`; `src/core/tweaks_catalog.rs`; `src/ui/views/dns.rs:99,106,136`; `src/ui/views/dashboard.rs:346,376`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Traducidos los textos de la UI (DNS, tienda, «Thread error», «Cargando...», avisos de privacidad DNS). Los textos que vienen del núcleo (tweaks, categorías, Debloater, `CoreError`) siguen solo en español: diferido por decisión del autor. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.
- **Cierre parcial** (2026-11-25, rama `auditoria/buenas-practicas`, decisión del autor): los avisos se traducen al mostrarse (`Msg`, `IN-03`) y cada `CoreError` muestra su título en el idioma del usuario con el detalle técnico detrás. Siguen en español los catálogos de core (ajustes, Debloater, limpiador, restos, menú contextual) y el detalle de cada error (va con `AR-06`). Verificado: `cargo test` (76 + 4 de integración), `clippy --all-targets -- -D warnings` y `fmt --check` en verde; en la app sin elevar, «236 dispositivos detectados.» pasa a «236 devices detected.» al cambiar de idioma, y el error del Debloater sin admin pasa de «Administrator rights required: …» a «Hace falta ejecutar como administrador: …».
- **Avance** (2026-11-25): `ui/i18n/core_text.rs` traduce en la UI los textos de los catálogos de core (ajustes del motor y sus categorías, apps, categorías y ajustes del Debloater, categorías del limpiador y de restos, pasos fijos del motor) más plantillas con un dato («Servicio '{}' detenido y deshabilitado»). El español de core es la clave, como en gettext: core no cambia y el test `catalogos_de_core_traducidos` recorre sus catálogos y falla si falta una traducción (comprobado quitando una). Inicio, Debloater, Limpiador y Desinstalador la usan. Siguen en español los detalles con datos que no cubren las plantillas y el detalle de cada error (`AR-06`). Verificado: `cargo test` (78 + 4) y `clippy --all-targets -- -D warnings` en verde; **sin recorrer en la app** (la pantalla estaba tapada por otra ventana).
- **Cierre final** (2026-11-25): decisión: el título de cada error sale en el idioma del usuario y el detalle técnico queda como lo arma core (nombre de API, ruta, código del sistema), igual que Windows no traduce un HRESULT. Todo lo demás con texto fijo se traduce: catálogos de ajustes, Debloater, limpiador, restos, categorías de la tienda, rellenos de hardware, tipos de sensor, diálogos previos a Dioxus y avisos (`Msg`). Los tests `catalogos_de_core_traducidos` y `textos_completos` impiden que un texto nuevo quede sin traducir. Recorrido en inglés (2026-11-25) sin textos en español salvo ese detalle técnico. Descartado: traducir cada mensaje de error (cientos de cadenas con datos mezclados, sin consumidor que los necesite).

<a id="ui-12"></a>
### UI-12 · El plan de optimización y el Debloater no explican lo que hacen
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/ui/views/dashboard.rs:371-387` (no se renderiza `item.detail`); `src/ui/views/debloater.rs:378-379`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Plan y resultados muestran `detail`; el Debloater muestra la descripción de apps y ajustes. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="ui-13"></a>
### UI-13 · «Reinicio requerido» aparece cuando basta cerrar sesión, y «Reiniciar ahora» fuerza sin avisar
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Dónde**: `src/ui/views/dashboard.rs:202-203`; `src/core/win_common.rs:575-578` (`EWX_REBOOT|EWX_FORCEIFHUNG`).
- **Cierre** (2026-11-24, rama `fix/auditoria`): El modal dice «Cierra sesión o reinicia» y avisa que reiniciar cierra las apps abiertas. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="ui-14"></a>
### UI-14 · Sensores: «CPU / Placa (WMI ACPI)» es una zona térmica ACPI y dos GPU iguales comparten `key`
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: design-challenger, code-auditor · **Evidencia**: inferido / observado · **Estado**: Resuelto
- **Dónde**: `src/core/sensors.rs:724,764`; `src/ui/views/sensors.rs:36,145`; `src/ui/views/hardware_tab.rs:128`.
- **Cierre** (2026-11-24, rama `fix/auditoria`): las zonas ACPI (WMI y contador de rendimiento) se llaman «ACPI (zona)» con tipo «Zona térmica ACPI» y la sección «Zonas térmicas ACPI»; nombres de GPU repetidos con « #n» y claves por índice; test `nombres_de_sensores_repetidos_se_distinguen`. Comprobado en la app. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="ui-15"></a>
### UI-15 · Detalles de textos y catálogo
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: design-challenger, code-auditor · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: Steam como «vEvergreen» (`views/tools.rs:414`); Firefox siempre `lang=es-ES` y Battle.net `--lang=esES`
  (`app_store.rs:184,380`); el benchmark DNS mide ping ICMP y rotula «Mejor» (`views/dns.rs:57-59`); el subtítulo del Debloater dice
  cosas distintas por idioma (`views/debloater.rs:194`); «Extraer aquí» aparece en todo `.gz` aunque un .gz suelto falle
  (`context_menu.rs:48-52`); comprimir `mi.proyecto\` genera `mi.zip` (`main.rs:276-277`).

<a id="ui-16"></a>
### UI-16 · Hardware lista la misma GPU dos veces y muestra el adaptador de software de Microsoft
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: recorrido de la app (2026-11-24) · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: con un controlador de pantalla virtual (IddCx, p. ej. «Virtual Display Driver») `EnumAdapters1` devuelve la misma
  RX 7800 XT dos veces, con LUID distinto pero igual proveedor, dispositivo, subsistema y VRAM; `Win32_VideoController` solo ve una.
  También aparece «Microsoft Basic Render Driver» (1414:008C) con `Flags = 0`, que no es una GPU física.
- **Dónde**: `src/core/specs.rs` (`read_dxgi_gpus`).
- **Propuesta**: descartar el render de software de Microsoft y unir las entradas con el mismo hardware. Contra: dos GPU idénticas
  reales (multi-GPU del mismo modelo) se verían como una.
- **Cierre** (2026-11-24, rama `fix/auditoria`): `keep_gpu_adapter` descarta el render de software de Microsoft y une las entradas con el mismo hardware; test `gpu_repetida_y_render_de_software_se_descartan`. Comprobado en la app: Hardware muestra una sola RX 7800 XT. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.

<a id="ui-17"></a>
### UI-17 · `LoadingState` no muestra el spinner y `ErrorState` se ve igual que «no hay datos»
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: auditoría de buenas prácticas 24/11 (estilos) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: los componentes usan las clases `state-spinner` y `state-error`, que no están definidas en `assets/main.css`. El div
  del spinner queda vacío y sin tamaño (Dashboard, DNS, Hardware y Desinstalador solo muestran el texto), y un error usa el mismo
  borde punteado neutro que el estado vacío.
- **Dónde**: `src/ui/components/mod.rs:25,44`; `assets/main.css` (sin esas reglas).
- **Propuesta**: `.state-spinner` de 24px con `border-top-color: var(--accent)` y `@keyframes`, quieto bajo
  `prefers-reduced-motion`; `.state-error` con borde sólido `var(--danger)` y título en `var(--danger-text)`.
- **Cierre** (2026-11-24, rama `auditoria/buenas-practicas`): `.state-spinner` (24px, gira; quieto con `prefers-reduced-motion`) y `.state-error` (borde sólido de peligro, título en `--danger-text`) en `main.css`. Verificado: `cargo test` (37) y `clippy --all-targets -- -D warnings` en verde en Windows. No revisado en la app.

<a id="ui-18"></a>
### UI-18 · Texto en colores de estado y acento por debajo de 4,5:1 (fuera del alcance de UI-08)
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: auditoría de buenas prácticas 24/11 (estilos) · **Evidencia**: derivado (fórmula WCAG sobre los hex de `main.css`, recalculada por el agente principal) · **Estado**: Resuelto
- **Qué pasa**: UI-08 creó `--*-text` para texto, pero quedan usos del color de relleno como texto y estados no calibrados:
  - `--danger` como texto sobre `--surface` en Nord: 2,46:1 (Sensores, Herramientas, Desinstalador); `--warning` en Claro: 3,19:1.
  - Pestaña activa del menú superior (`color: var(--accent)` sobre su fondo al 16 %, 11px): Oscuro 3,81 · Nord 3,76 · Claro 4,13 ·
    Carmesí 4,17. Es el control que siempre está en pantalla.
  - `--on-accent` sobre `--accent-hover` (hover de `.btn-primary`): Oscuro 3,64 · Carmesí 4,18.
- **Dónde**: `src/ui/views/sensors.rs:179-183`, `tools.rs:211,491`, `uninstaller.rs:673`, `cleaner.rs:252`; `assets/main.css:239-242`
  (`.top-nav-item.active`) y `--accent-hover` de cada tema.
- **Propuesta**: regla «`--success`, `--warning`, `--danger` y `--accent` solo para fondos y bordes; texto siempre con `--*-text`»,
  con clases `.text-success|warning|danger|accent`; `.top-nav-item.active { color: var(--accent-text) }`; recalcular
  `--accent-hover` por tema hasta ≥ 4,5:1 con `--on-accent`.
- **Cierre** (2026-11-24, rama `auditoria/buenas-practicas`): todo texto inline con color de estado o acento pasa a `--*-text` (12 sitios), clases `.text-success|warning|danger|accent`, pestaña activa con `--accent-text` y `--accent-hover` aclarado en Oscuro (`#60a5fa`, 7,41:1) y Carmesí (`#f75d78`, 6,35:1). Verificado: `cargo test` (37) y `clippy --all-targets -- -D warnings` en verde en Windows. No revisado en la app.

# Expedientes · Diseño y producto (`UX-`)


<a id="ux-01"></a>
### UX-01 · «Desinstalar» no pide confirmación y desinstala en modo silencioso
- **Afecta**: Usuario · **Severidad**: Alta · **Origen**: design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: el botón llama directo a `start_uninstall_and_scan`; el core prefiere `QuietUninstallString` y fuerza `/qn /norestart` en MSI.
- **Dónde**: `src/ui/views/uninstaller.rs:555-568`; `src/core/uninstaller.rs:571-597`.
- **Propuesta**: modal con el nombre de la app y «se desinstalará sin preguntar».
- **Cierre** (2026-11-24, rama `fix/auditoria`): Confirmación con el nombre de la app y «se ejecutará en modo silencioso». Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.


<a id="ux-02"></a>
### UX-02 · «Optimizar Sistema» aplica sin confirmar tweaks sin base o con descripciones equivocadas
- **Afecta**: Usuario, Sistema · **Severidad**: Media · **Origen**: design-challenger · **Evidencia**: observado + fuentes · **Estado**: Resuelto
- **Qué pasa**: `NetworkThrottlingIndex=0xFFFFFFFF` (sin documentación de Microsoft como optimización; análisis que miden más latencia
  DPC); `SystemResponsiveness` descrito como «para procesos en primer plano» cuando es la reserva de CPU de MMCSS; desactivar la
  aceleración del ratón (preferencia personal); SysMain deshabilitado; `dmwappushservice` deshabilitado (lo usa MDM/Intune, inferido).
- **Dónde**: `src/core/tweaks_catalog.rs:139-197,220-245`; `src/ui/views/dashboard.rs:282-293`.
- **Fuentes**: [Microsoft Learn MMCSS](https://learn.microsoft.com/en-us/windows/win32/procthread/multimedia-class-scheduler-service),
  [djdallmann GamingPCSetup](https://djdallmann.github.io/GamingPCSetup/CONTENT/RESEARCH/NETWORK).
- **Propuesta**: confirmación con el plan; sacar NetworkThrottlingIndex y ratón del perfil automático o dejarlos opcionales desmarcados.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): «Optimizar Sistema» ya pedía confirmación con el plan. Ahora salen del perfil automático `NetworkThrottlingIndex`, la aceleración del ratón (preferencia personal), `dmwappushservice` (lo usa MDM/Intune) y `SysMain` (Windows ya lo ajusta solo en SSD y en HDD ayuda); `SystemResponsiveness` se queda con su descripción corregida (es la reserva de CPU de MMCSS). Los ajustes retirados siguen en la tabla única con `in_profile: false` para que un respaldo anterior se valide y se revierta. Prueba: `ajustes_sin_base_fuera_del_perfil_pero_validos_al_revertir`.


<a id="ux-03"></a>
### UX-03 · «Optimizar RAM» es una práctica desacreditada y se anuncia como mejora
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: design-challenger · **Evidencia**: fuente · **Estado**: Resuelto
- **Qué pasa**: `trim_working_sets` vacía el working set de todos los procesos; fuerza fallos de página y expulsa código útil (Russinovich,
  «The Memory-Optimization Hoax»). La UI dice «Optimización de RAM Completada».
- **Dónde**: `src/core/sys_tools.rs:66+`; `src/ui/views/tools.rs:146`.
- **Propuesta**: retirarlo o rotularlo «puede ralentizar temporalmente».
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): Se retira «Optimizar RAM» (la tarjeta, el diálogo, `trim_working_sets` y sus textos): vaciar el working set no libera memoria útil, solo la devuelve a Windows para volver a pedirla. `sys_tools.rs` conserva `open_folder_in_explorer`.


<a id="ux-04"></a>
### UX-04 · «Aplicar DNS» cambia todos los adaptadores sin preguntar y oculta el aviso de privacidad
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: design-challenger · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: rompe DNS de dominio en PCs de empresa o un Pi-hole; `privacy_notice` existe por preset pero no se usa en `src/ui`.
- **Dónde**: `src/ui/views/dns.rs:92-96`; `src/core/dns.rs:43-72`.
- **Propuesta**: confirmar mostrando los adaptadores afectados y el aviso de privacidad.
- **Cierre** (2026-11-24, rama `fix/auditoria`): Confirmación con los adaptadores físicos afectados, el aviso de privacidad del preset y el riesgo en redes de empresa. Verificado: `cargo test` y `clippy --all-targets -- -D warnings` en verde en Windows; interfaz recorrida sin elevación (2026-11-24). Las acciones que cambian el sistema no se ejecutaron.

# Expedientes · Pruebas (`TST-`)


<a id="tst-01"></a>
### TST-01 · El repositorio no tiene ni un test
- **Afecta**: Desarrollador · **Severidad**: Alta · **Origen**: code-auditor (las dos áreas) · **Evidencia**: observado (`#[test]` y `cfg(test)` en `src/`: 0; no existe `tests/`) · **Estado**: Resuelto
- **Qué pasa**: toda la lógica de respaldo, restauración, saneo de rutas y heurística de restos está sin red.
- **Propuesta**: empezar por funciones puras: `sanitize_archive_rel_path`, `validate_path_components`, `build_app_tokens`/`matches_any_token`,
  `parse_cmd_exe_and_args`, `is_safe_registry_subkey_to_delete`, `find_newer_curated_version`, `parse_version_tuple`, `parse_smbios_type17`;
  luego los de `SYS-06`, `SYS-07`, `SYS-10` y `SYS-12` y el de `SEC-01`.
- **Cierre parcial** (2026-11-24, rama `fix/auditoria`): 36 tests en 14 archivos (funciones puras de la lista, `SEC-01`, `SYS-01`, `SEC-03/10`, `SYS-02/20`, `UI-02/14/15/16`, `ERR-12`), en verde con `cargo test` en Windows. Se comprobó que protegen: al romper la validación de raíz de `SEC-01` y el destino libre de `SYS-01`, sus tests fallan. `build.rs` aplica el manifiesto de administrador solo al ejecutable (`compile_for`) y el binario tiene `test = false`, para que `cargo test` corra sin elevación. Pendiente: tests de `SYS-06/07/10/12`, que necesitan registro y respaldos.
- **Cierre final** (2026-11-26, rama `auditoria/buenas-practicas`): tests de `SYS-06` (respaldo dañado del motor, DNS y Debloater: error y el archivo intacto), `SYS-07` (`restore_dns_with`: restaurar escribe IPv4 e IPv6 aunque estén vacíos; IPv6 deshabilitado no es error), `SYS-10` (`restore_all`: un fallo es error y el respaldo se conserva) y `SYS-12` (`rollback_can_delete_backup`). Se comprobó que protegen: con cada regla rota a propósito los seis fallan; restauradas, `cargo test` da 107 en verde.


## Auditoría del código de v4.2.0 (25/11/2026)

Código nuevo del commit `0a0f5ec` (v4.2.0, pestaña Drivers, 34 apps nuevas en la tienda con restaurador UWP, temas y puente de
LibreHardwareMonitor), fusionado sobre `auditoria/buenas-practicas` en `4767abf`. Tres pasadas estáticas en paralelo (seguridad,
corrección, buenas prácticas), sin ejecutar las acciones de sistema. Lo que dos pasadas encontraron por separado quedó en un solo ID.

<a id="sec-30"></a>
### SEC-30 · El ZIP de drivers Intel se ejecuta e instala sin firma ni hash
- **Afecta**: Sistema · **Severidad**: Alta · **Origen**: auditoría v4.2.0 · **Evidencia**: confirmado (camino leído) · **Estado**: Resuelto
- **Qué pasa**: la rama ZIP de `install_vendor_update` baja el archivo con el cliente propio (`wininet_get_bytes`), sin
  `secure_download_and_verify`, sin `allowed_hosts` (solo `contains("downloadmirror.intel.com")`, una subcadena) y sin hash ni firma.
  Lo extrae con `zip::ZipArchive::extract` (sin el saneo del archivador, ver SEC-26) y ejecuta `setup.exe`/`installer.exe`/`igxpin.exe`
  como administrador con `Command::spawn`, fuera de un Job. Sin ejecutable, `pnputil /install` instala cualquier driver firmado del ZIP,
  incluido uno viejo y vulnerable (BYOVD).
- **Dónde**: `src/core/drivers.rs:1589-1636`, `1841-1849`, `470-571`.
- **Propuesta**: `StagedDownload` con `DownloadPolicy` de hosts exactos; extraer con `ArchiveManager`; ejecutar solo tras
  `verify_authenticode_on_handle` con CN de Intel y dentro de `run_in_job`.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): `install_vendor_update` toma hosts y firmante de `vendor_policy` (fijos por fabricante, no de la red), valida el host exacto de la URL y del destino final, baja el ZIP con `security::http`, lo extrae con `ArchiveManager` y solo ejecuta un instalador con firma de Intel, dentro de un Job y esperando a que termine. El `.exe` de NVIDIA va por `StagedDownload` + `reopen_verified_for_exec` + `run_in_job`. La URL de Intel del JSON ya no se acepta por subcadena. Verificado: `cargo test` (60) y `clippy --all-targets -- -D warnings` en verde en Windows; sin probar instalando en una VM.

<a id="sec-31"></a>
### SEC-31 · `winget.exe` sale de una carpeta del usuario y, si falla el token del Explorador, corre elevado
- **Afecta**: Sistema · **Severidad**: Alta · **Origen**: auditoría v4.2.0 · **Evidencia**: confirmado el camino; derivado que el fallo del token se provoque · **Estado**: Resuelto
- **Qué pasa**: `resolve_winget_binary` prueba `%LocalAppData%\Microsoft\WindowsApps\winget.exe` (escribible por el usuario), luego
  System32 y al final `winget.exe` relativo. `duplicate_desktop_shell_primary_token().ok()` convierte el fallo en `None` y `run_in_job`
  lanza el binario con el token de administrador. Un malware del mismo usuario planta su `winget.exe`, mata `explorer.exe` y espera a
  que se pulse «Restaurar UWP»: pasa de integridad media a alta.
- **Dónde**: `src/core/store/app_store.rs:1444-1458`, `1597-1610`.
- **Propuesta**: exigir el token (si falla, abortar); resolver winget solo desde el paquete firmado `Microsoft.DesktopAppInstaller`
  bajo `Program Files\WindowsApps` con Authenticode de Microsoft; quitar el último recurso relativo.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): winget solo corre con el token del usuario dueño del escritorio (si no se obtiene, se aborta) y se resuelve desde el perfil de ese token; sin System32 ni nombre relativo. Con su propio token, reemplazar el alias no da privilegios. Verificado: `cargo test` (60) y `clippy --all-targets -- -D warnings` en verde en Windows; sin probar instalando en una VM.

<a id="sec-32"></a>
### SEC-32 · Proxy y raíces de certificados de HKCU permiten interceptar el HTTPS elevado y falsificar firmas validadas solo por CN
- **Afecta**: Sistema · **Severidad**: Alta · **Origen**: auditoría v4.2.0 · **Evidencia**: probable (comportamiento documentado de Windows, no probado) · **Estado**: Resuelto
- **Qué pasa**: el proceso elevado comparte HKCU con el usuario. Un malware del usuario fija un proxy en `Internet Settings` y planta una
  raíz en `HKCU\Software\Microsoft\SystemCertificates\Root`. WinInet (`INTERNET_OPEN_TYPE_PRECONFIG`) y WinVerifyTrust confían en el
  almacén del usuario: el atacante sirve los JSON/HTML/ZIP de drivers (SEC-30, SEC-33) y firma un `.exe` con CN «NVIDIA Corporation» o
  «Intel Corporation» que pasa la verificación por CN. Las entradas de la tienda con SHA-256 fijo quedan a salvo. La causa es anterior
  a v4.2.0 (primitivas de `security/`), pero el código nuevo es lo más expuesto.
- **Dónde**: `src/core/drivers.rs:475`, `578`; `src/core/security/http.rs:49`; `src/core/security/authenticode.rs:57-70`, `150`.
- **Propuesta**: `INTERNET_OPEN_TYPE_DIRECT` o proxy leído de HKLM; fijar thumbprint o raíz además del CN, o validar la cadena con un
  motor que use solo las raíces de LocalMachine.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): la firma de todo ejecutable se vuelve a encadenar con el motor de la máquina (`HCCE_LOCAL_MACHINE`): una raíz agregada en HKCU ya no sirve para falsificar un CN (test con `msedge.exe`). Queda el transporte: WinInet sigue usando el proxy del usuario, así que los datos (JSON, HTML del Catálogo) se pueden manipular; solo deciden URLs que pasan por listas de hosts y firma, salvo el CAB del Catálogo (`SEC-33`). Verificado: `cargo test` (60) y `clippy --all-targets -- -D warnings` en verde en Windows; sin probar instalando en una VM.
- **Cierre final** (2026-11-25): por decisión del autor, el cliente HTTPS común (`security/http.rs`) ya no abre WinInet con `INTERNET_OPEN_TYPE_PRECONFIG` (el proxy de HKCU): usa el proxy WinHTTP de la máquina (`WinHttpGetDefaultProxyConfiguration`, HKLM, lo fija un admin con `netsh winhttp set proxy`) o la conexión directa, con `<local>` como exclusión para no leer la del usuario. Costo aceptado: en una red con proxy obligatorio configurado solo por usuario, las descargas fallan hasta que un admin fije el proxy de máquina. Verificado: test `proxy_de_la_maquina_o_directo`, `catalogo_en_vivo` (GET y POST reales) en verde sin proxy WinHTTP, `cargo test` (72 + 2), `clippy --all-targets -- -D warnings` y `fmt --check`; sin probar detrás de un proxy real.
- **Verificación final** (2026-11-26): en una VM (`paso_9_proxy`): con `netsh winhttp set proxy 127.0.0.1:9` la consulta de actualizaciones falla (la app usa el proxy de la máquina) y al quitarlo vuelve a responder.

<a id="sec-33"></a>
### SEC-33 · El CAB del Catálogo se baja sin hash ni lista blanca y su nombre en disco sale de la URL
- **Afecta**: Sistema · **Severidad**: Media · **Origen**: auditoría v4.2.0 · **Evidencia**: confirmado el camino; explotable con SEC-32 · **Estado**: Resuelto
- **Qué pasa**: la URL del CAB se acepta si contiene `download.windowsupdate.com`; el último segmento se usa como nombre de archivo
  (acepta `..\` y rutas absolutas: crear una DLL nueva en System32 como administrador). El `update_id` del HTML solo rechaza
  `\ / . espacio`, así que admite `:` y comillas, que llegan al JSON del POST y a `cache_root.join`. No se usa el digest que publica el
  propio Catálogo, y `pnputil` instala cualquier driver firmado del CAB.
- **Dónde**: `src/core/drivers.rs:1272-1282`, `1290-1350`.
- **Propuesta**: `validate_https_host` exacto sobre la URL final, nombre fijo (`driver.cab`), `update_id` parseado como GUID y
  verificación del digest antes de `expand`.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): `update_id` tiene que ser un GUID (`is_guid`, también en la búsqueda); `find_catalog_cab_url` acepta solo `.cab` con host exacto de `CATALOG_CAB_HOSTS`; el CAB se baja con `security::http` validando el host final y el tamaño, se guarda como `driver.cab` en una carpeta temporal que se borra, y tiene que estar firmado por Microsoft (Authenticode sobre el handle que queda abierto) antes de `expand`. `expand` y `pnputil` van por `run_captured` con timeout. Tests `update_id_solo_guid` y `enlace_cab_del_catalogo`. Sin confirmar en una VM que todos los CAB del Catálogo traen firma Authenticode: si alguno no la trae, falla de forma segura. Verificado: `cargo test` (62) y `clippy --all-targets -- -D warnings` en verde en Windows; sin probar instalando en una VM ni revisado en la app.

<a id="sec-34"></a>
### SEC-34 · `DriverCache` no se borra nunca y puede bloquear la carpeta de datos
- **Afecta**: Sistema, Usuario · **Severidad**: Media · **Origen**: auditoría v4.2.0 · **Evidencia**: confirmado (crecimiento); probable (bloqueo) · **Estado**: Resuelto
- **Qué pasa**: el `.cab` y `extracted/` del Catálogo, el `.exe` de NVIDIA (~700 MB por versión) y `ext_<nonce>` del ZIP de Intel quedan
  en `ProgramData\OtterSwiss\DriverCache` para siempre (solo se borra el `.zip` en una rama). Además `verify_tree_owned_by_admins`
  falla por profundidad mayor que 8: un paquete con muchos niveles hace fallar todo `ensure_admin_only_data_dir()` posterior, y con
  él respaldos, rollback y descargas de toda la app.
- **Dónde**: `src/core/drivers.rs:1325-1350`, `1602-1651`, `1664-1678`; `src/core/security/data_dir.rs:48`; `src/core/security/acl.rs:147-155`.
- **Propuesta**: extraer en un staging que se borre al soltarse (como `StagedDownload`) o excluir `DriverCache` del recorrido. Test: la
  carpeta queda vacía tras instalar.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): los paquetes de fabricante se bajan y extraen en una carpeta que se borra al terminar (`VendorScratch`) y el `.exe` va por `StagedDownload`, que también se borra. Falta el CAB del Catálogo y el límite de profundidad de `verify_tree_owned_by_admins`. Verificado: `cargo test` (60) y `clippy --all-targets -- -D warnings` en verde en Windows; sin probar instalando en una VM.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): fabricante y Catálogo trabajan en `ScratchDir` (`DriverCache\<tipo>\<id>_<nonce>`), que se borra al soltarse, y el `.exe` va por `StagedDownload`; ya no queda nada en `DriverCache` que pueda crecer o hacer fallar `verify_tree_owned_by_admins`. Verificado: `cargo test` (62) y `clippy --all-targets -- -D warnings` en verde en Windows; sin probar instalando en una VM ni revisado en la app.

<a id="sec-35"></a>
### SEC-35 · Entradas versionadas de la tienda sin SHA-256 y firmantes sin confirmar
- **Afecta**: Sistema · **Severidad**: Baja · **Origen**: auditoría v4.2.0 · **Evidencia**: confirmado (lectura); desconocido si los CN son reales · **Estado**: Resuelto
- **Qué pasa**: Moonlight, ShareX, PowerToys, Rufus, VLC, Everything, Sublime, Node, Python y GOG tienen versión fija y solo CN, contra
  el cierre de SEC-12 («fijar SHA-256 en todo paquete versionado»); con SEC-32 el CN es falsificable. Sin confirmar: «Cameron Gutman»,
  «ShareX Team|Jaex» y «David Carpenter» como CN reales (si no lo son, fallan de forma segura).
- **Dónde**: `src/core/store/app_store.rs` (entradas nuevas frente a `adf794d`).
- **Propuesta**: fijar SHA-256 en cada entrada con versión; test de catálogo que lo exija.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`, decisión del autor): la tienda instala todo con `winget install` dentro de nuestro Job (plazo de 30 minutos y cancelación). Cada app del catálogo tiene una fuente (`InstallSource::Winget { id, id_es, scope }` o `Store { id }`) en vez de URL, hosts, hash, firmante, versión y argumentos. winget comprueba el SHA-256 del manifiesto revisado en el repositorio de Microsoft (como administrador no se puede saltar) y trae siempre la última versión con sus argumentos silenciosos. Como administrador corre el winget de App Installer de `Program Files\WindowsApps` (ruta por `GetPackagesByPackageFamily`, firma de Microsoft verificada y archivo bloqueado mientras corre); las apps por usuario (Discord, Spotify, Playnite, VS Code) y las de la Store corren con el token del usuario (`SEC-31`). Se pierde la segunda verificación de firma propia del instalador. Ninguna entrada tiene ya versión fija ni firmante a mano. Verificado: `cargo test` (76 + 4 de integración; `winget_de_la_maquina` en verde: encuentra App Installer y verifica su firma), `clippy --all-targets -- -D warnings` y `fmt --check`; Tienda y Desinstalador recorridos sin elevar. Sin probar: una instalación real como administrador (pide una VM o Windows Sandbox).

<a id="sec-36"></a>
### SEC-36 · El parser del Catálogo corta el HTML por bytes y puede entrar en pánico
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: auditoría v4.2.0 (seguridad y corrección) · **Evidencia**: probable · **Estado**: Resuelto
- **Qué pasa**: `&html[abs_pos-64..abs_pos]` cae en medio de un carácter UTF-8 (por ejemplo «®» en un título): pánico, `run_full_scan`
  aborta y la vista muestra «Error de hilo».
- **Dónde**: `src/core/drivers.rs:1214`.
- **Propuesta**: `get(..)` con `floor_char_boundary`, o trabajar sobre bytes.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): el corte hacia atrás avanza hasta `is_char_boundary`. Verificado: `cargo test` (62) y `clippy --all-targets -- -D warnings` en verde en Windows; sin probar instalando en una VM ni revisado en la app.

<a id="sec-37"></a>
### SEC-37 · Drivers, firmware y paquetes de fabricante se instalan con un clic, sin confirmar ni respaldar
- **Afecta**: Sistema, Usuario · **Severidad**: Media · **Origen**: auditoría v4.2.0 (seguridad y corrección) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: los drivers WUA que no son firmware quedan preseleccionados, incluidos los opcionales (`BrowseOnly`, `is_optional` se
  calcula y no se usa). Los botones de fabricante y Catálogo instalan sin `ConfirmDialog`, sin punto de restauración y sin
  `export_driver_store_backup`; firmware y BIOS también con un clic. `AcceptEula()` se llama solo y winget pasa
  `--accept-package-agreements`. La vista entrega al core el `VendorDriverUpdate` completo, URL incluida. Es el patrón 8.
- **Dónde**: `src/ui/views/drivers.rs:109-121`, `164-188`, `540-553`, `600-614`; `src/core/drivers.rs:1101-1106`; `src/core/store/app_store.rs:1595`.
- **Propuesta**: no preseleccionar opcionales; confirmar con la lista concreta (obligatorio si hay firmware); ofrecer respaldo antes;
  que el core reciba solo un ID y resuelva la URL.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): los tres caminos (Windows Update, fabricante y Catálogo) pasan por un `ConfirmDialog` con la lista concreta, aviso rojo si hay firmware o BIOS y una casilla, marcada por defecto, para respaldar el Driver Store antes (si el respaldo falla, no se instala). Los drivers opcionales y el firmware ya no se preseleccionan. Quedan `AcceptEula()` automático tras la confirmación y la URL que viaja con el `VendorDriverUpdate` (el core ya no confía en ella: `SEC-30`). Verificado: `cargo test` (62) y `clippy --all-targets -- -D warnings` en verde en Windows; diálogo recorrido en la app sin elevar (español e inglés, con y sin firmware, Escape y Cancelar) con actualizaciones ficticias; sin probar instalando en una VM.

<a id="sys-25"></a>
### SYS-25 · El escaneo de drivers se salta la política de exclusión y WSUS
- **Afecta**: Sistema · **Severidad**: Alta · **Origen**: auditoría v4.2.0 · **Evidencia**: observado (la política solo alimenta un aviso); inferido que WUA devuelva drivers · **Estado**: Resuelto
- **Qué pasa**: con `ExcludeWUDriversInQualityUpdate=1` o un servidor WSUS, la búsqueda fuerza `ssWindowsUpdate`, ofrece e instala
  drivers igual, y el aviso «la política está bloqueando drivers» aparece junto a la lista. En equipos gestionados se salta al administrador.
- **Dónde**: `src/core/drivers.rs:916-918`, `1053-1055`, `1682-1684`; `src/ui/views/drivers.rs:120`, `353-357`.
- **Propuesta**: con la política activa, no buscar ni instalar (o pedir confirmación explícita); usar `ssDefault`.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): con `ExcludeWUDriversInQualityUpdate=1` o `UseWUServer=1` el escaneo no busca nada y las tres funciones de instalación devuelven error; la vista lo explica. La búsqueda usa `ssDefault` (el servidor del administrador) en vez de forzar Windows Update. Verificado: `cargo test` (62) y `clippy --all-targets -- -D warnings` en verde en Windows; sin probar instalando en una VM ni revisado en la app.

<a id="sys-26"></a>
### SYS-26 · Un driver instalado desde la app no se puede revertir
- **Afecta**: Sistema, Usuario · **Severidad**: Media · **Origen**: auditoría v4.2.0 · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: instalar (WUA, Catálogo o fabricante) no crea respaldo ni punto de restauración. «Respaldar Drivers OEM» exporta, pero no
  hay forma de restaurar ni de quitar el `oemNN.inf` agregado.
- **Dónde**: `src/core/drivers.rs:855-887` (no hay función de restaurar).
- **Propuesta**: punto de restauración o export antes de instalar; revertir con `pnputil /delete-driver` del INF añadido, registrado en
  el rollback.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): cada instalación (Windows Update, Catálogo, fabricante) compara `%WINDIR%\INF\oem*.inf` antes y después y guarda los paquetes agregados en `driver_installs.json` (carpeta solo-admin, leído con `read_backup` y filtrado a nombres `oemN.inf`). La pestaña Drivers lista lo instalado desde OtterSwiss y «Quitar» (con confirmación) corre `pnputil /delete-driver oemN.inf /uninstall /force`: los dispositivos vuelven al driver que quede. Solo acepta paquetes del historial propio (test `solo_paquetes_oem`). Verificado: `cargo test` (68) y `clippy --all-targets -- -D warnings` en verde; tarjeta y diálogo recorridos en la app sin elevar con datos ficticios; sin probar quitando un driver real en una VM. No crea punto de restauración.

<a id="sys-27"></a>
### SYS-27 · El JSON de Intel puede ofrecer el paquete de otro dispositivo
- **Afecta**: Sistema, Usuario · **Severidad**: Media · **Origen**: auditoría v4.2.0 · **Evidencia**: derivado (formato de `dsadata` desconocido) · **Estado**: Resuelto
- **Qué pasa**: el primer objeto que contiene `VEN_x&DEV_y` en algún descendiente (puede ser la raíz) toma la primera URL de todo el
  subárbol. `seen_urls.insert` consume la URL aunque no se ofrezca. Serializa cada subárbol de un JSON de 32 MB por objeto: lento.
- **Dónde**: `src/core/drivers.rs:1755-1777`.
- **Propuesta**: emparejar a nivel de paquete (objeto con URL e IDs propios). Test con un fixture de dos paquetes.
- **Cierre** (2026-11-25): el código que emparejaba el JSON de Intel ya no existe (`ERR-25`): ese servicio nunca devolvió JSON.

<a id="err-15"></a>
### ERR-15 · Winget toma como éxito «no se encontró la app»
- **Afecta**: Usuario · **Severidad**: Alta · **Origen**: auditoría v4.2.0 · **Evidencia**: probable (tabla de códigos de winget) · **Estado**: Resuelto
- **Qué pasa**: se acepta `0x8A150014` (`APPINSTALLER_CLI_ERROR_NO_APPLICATIONS_FOUND`): un ID inexistente o la fuente msstore caída
  se informan como «Listo». Falta `0x8A150061` (ya instalada). El timeout de 420 s no es `INSTALLER_TIMEOUT`.
- **Dónde**: `src/core/store/app_store.rs:1612`.
- **Propuesta**: constantes con nombre, quitar `0x8A150014` y test de la función que clasifica el código.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): `winget_exit_is_installed` con constantes con nombre: 0, «ya al día» y «ya instalada»; «no encontrada» es fallo (test `codigos_de_winget`). Timeout como `WINGET_TIMEOUT`. Verificado: `cargo test` (60) y `clippy --all-targets -- -D warnings` en verde en Windows; sin probar instalando en una VM.

<a id="err-16"></a>
### ERR-16 · LibreWolf, BleachBit y VSCodium no se instalan nunca
- **Afecta**: Usuario · **Severidad**: Alta · **Origen**: auditoría v4.2.0 · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: no tienen SHA-256 ni firmante; `secure_download_and_verify` rechaza la política («Política de descarga inválida»).
- **Dónde**: `src/core/store/app_store.rs` (`librewolf`, `bleachbit`, `vscodium`); `src/core/security/download.rs:55-60`.
- **Propuesta**: fijar SHA-256 o CN; test que recorra `CURATED_CATALOG` y exija verificación en todo paquete directo.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): SHA-256 oficiales para VSCodium (`.sha256` del release) y BleachBit (`bleachbit-4.6.2-sha256sum.txt`). LibreWolf sale del catálogo: su URL apunta al registro de la AppImage de Linux y no hay hash publicado del instalador. Test `catalogo_verificable` exige SHA-256 o firmante en todo paquete directo. Verificado: `cargo test` (60) y `clippy --all-targets -- -D warnings` en verde en Windows; sin probar instalando en una VM.

<a id="err-17"></a>
### ERR-17 · Cinco apps de GitHub fallan por la lista de hosts
- **Afecta**: Usuario · **Severidad**: Alta · **Origen**: auditoría v4.2.0 · **Evidencia**: probable · **Estado**: Resuelto
- **Qué pasa**: Moonlight, ShareX, PowerToys, Rufus y VSCodium solo permiten `github.com` y `objects.githubusercontent.com`; GitHub
  redirige los assets a `release-assets.githubusercontent.com`, que las demás entradas y el actualizador sí tienen.
- **Dónde**: `allowed_hosts` de esas entradas en `src/core/store/app_store.rs`.
- **Propuesta**: constante compartida `GITHUB_DOWNLOAD_HOSTS` y test que la exija.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): `GITHUB_DOWNLOAD_HOSTS` compartida por las 12 entradas de GitHub; el test exige esa lista para toda URL de GitHub y que el host de cada URL esté permitido. Verificado: `cargo test` (60) y `clippy --all-targets -- -D warnings` en verde en Windows; sin probar instalando en una VM.

<a id="err-18"></a>
### ERR-18 · El informe de instalación de WUA inventa los contadores
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: auditoría v4.2.0 · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: con `orcSucceededWithErrors` se informa «OK: n-1, Fallos: 1»; si `ResultCode()` falla se asume ese valor; los fallos de
  `Add` se ignoran pero suman a `matched`; tras instalar la lista se vacía aunque haya fallos y se muestra el número crudo del enum.
- **Dónde**: `src/core/drivers.rs:1145`, `1169-1180`; `src/ui/views/drivers.rs:205-206`.
- **Propuesta**: contar con `IInstallationResult::GetUpdateResult(i)` y conservar los fallidos en la lista.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): el conteo sale de `GetUpdateResult(i)` de cada driver (si no se puede leer, cuenta como fallo); solo se cuentan los que entraron en la colección; la descarga sin código se toma como fallo. Con fallos, la lista queda en pantalla. Verificado: `cargo test` (67) y `clippy --all-targets -- -D warnings` en verde en Windows.

<a id="err-19"></a>
### ERR-19 · Lecturas HTTP cortadas a la mitad se toman como completas
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: auditoría v4.2.0 · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: si `InternetReadFile` falla a mitad se hace `break` y se devuelve `Ok` con datos truncados (un CAB cortado sale como
  «Error extrayendo», un JSON de NVIDIA cortado como «sin actualización»). `wininet_post_form` no fija timeouts, no mira el estado HTTP
  y corta en silencio a los 4 MiB.
- **Dónde**: `src/core/drivers.rs:558-559`, `573-663`.
- **Propuesta**: usar `security::http` (ver `AR-21` de PRACTICAS): `Err` al fallar, tope que falla, timeouts y estado en el POST.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): las descargas de fabricante y Catálogo pasan por `download_to_file` (falla si la lectura se corta o no coincide con `Content-Length`). Quedan `wininet_get_bytes` para los JSON/HTML y `wininet_post_form` (`AR-21`). Verificado: `cargo test` (62) y `clippy --all-targets -- -D warnings` en verde en Windows; sin probar instalando en una VM ni revisado en la app.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): drivers ya no tiene cliente HTTP propio: los JSON y el HTML van por `fetch_bytes` (`security::http`, estado 200, host final en lista y tope que falla) y el formulario del Catálogo por el nuevo `http::post_form` con timeouts. Prueba en vivo `catalogo_en_vivo` (ignorada por usar la red): búsqueda, POST y enlace al CAB contra el Catálogo real. Al probarla apareció que el parser buscaba `_link"` y el Catálogo usa comillas simples: la búsqueda del Catálogo nunca había encontrado nada; corregido. Verificado: `cargo test` (67) y `clippy --all-targets -- -D warnings` en verde en Windows.

<a id="err-20"></a>
### ERR-20 · Sin red o con un feed caído, el escaneo de drivers dice «completo» sin avisar
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: auditoría v4.2.0 · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: NVIDIA, Intel y Catálogo devuelven vacío en silencio; `notes` siempre es `Vec::new()`; si WUA falla pero hay resultados
  de fabricante, `wua_note` se descarta y la vista dice «Escaneo completo».
- **Dónde**: `src/core/drivers.rs:1469-1477`, `1547-1557`, `1704`, `1720`; `src/ui/views/drivers.rs:127-154`.
- **Propuesta**: propagar cada error a `notes` y mostrarlos siempre.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): NVIDIA e Intel devuelven error si no se pueden consultar o la respuesta no se entiende, y el Catálogo también; `run_full_scan` los junta en `notes` y la vista muestra el resumen con la lista de fuentes que fallaron (aviso ámbar). Verificado: `cargo test` (67) y `clippy --all-targets -- -D warnings` en verde en Windows.

<a id="err-21"></a>
### ERR-21 · `pnputil` recibe un comodín que no admite
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: auditoría v4.2.0 · **Evidencia**: probable · **Estado**: Resuelto
- **Qué pasa**: `pnputil /add-driver "<dir>\**\*.inf" /subdirs`: `**` no es un comodín de pnputil, así que falla siempre después de
  bajar y extraer hasta 900 MB.
- **Dónde**: `src/core/drivers.rs:1626-1636`.
- **Propuesta**: `"<dir>\*.inf" /subdirs`.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): `pnputil /add-driver <dir>\*.inf /subdirs /install` con `run_captured` y timeout. Verificado: `cargo test` (60) y `clippy --all-targets -- -D warnings` en verde en Windows; sin probar instalando en una VM.

<a id="err-22"></a>
### ERR-22 · CAB y ZIP de drivers enteros en RAM; se bajan `.msu` y `.exe` para rechazarlos después
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: auditoría v4.2.0 · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: hasta 350 MB (CAB) y 900 MB (ZIP) en memoria; una URL `.msu` o `.exe` se descarga entera y luego se rechaza con «no es
  un .CAB estándar».
- **Dónde**: `src/core/drivers.rs:1300-1303`, `1343-1344`, `1352`, `1418`, `1590-1594`.
- **Propuesta**: descarga a archivo por streaming (`StagedDownload`) y filtrar la URL antes de bajar.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): CAB y ZIP se bajan a archivo por bloques, y solo se acepta un enlace `.cab`. Verificado: `cargo test` (62) y `clippy --all-targets -- -D warnings` en verde en Windows; sin probar instalando en una VM ni revisado en la app.

<a id="err-23"></a>
### ERR-23 · Parseo de IDs de hardware y versiones: IDs ACPI rotos y NVIDIA ofrecido siempre
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: auditoría v4.2.0 · **Evidencia**: confirmado (lógica) · **Estado**: Resuelto
- **Qué pasa**: con `ACPI\VEN_INT&DEV_33A0`, `ven` sale `"INT&"` y el ID corto `VEN_INT&&DEV_…`. Si `friendly_gpu_version` devuelve
  `None` se compara `32.0.15.x` contra `566.xx`; con versión «Desconocida», `is_version_newer` da `true`: NVIDIA se ofrece siempre. La
  build `"22631"` inventada entra en la consulta a NVIDIA.
- **Dónde**: `src/core/drivers.rs:85-135`, `686-714`, `716-733`, `1489-1494`.
- **Propuesta**: cortar VEN/DEV en `&`; `is_newer -> Option<bool>` (`None` si no es numérica); build como `Option`. Tests de los parsers.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): `hwid_field` corta cada campo del Hardware ID en `&` o `\` (`ACPI\VEN_INT&DEV_33A0` da `INT`); `is_version_newer` no ofrece nada si alguna versión no es numérica; NVIDIA solo compara su versión pública (`566.xx`) y `read_windows_build` devuelve `None` en vez de inventar `22631`. Tests `id_pci_se_acorta_a_ven_dev`, `id_acpi_y_usb`, `version_desconocida_no_ofrece_actualizar` y `version_amigable_de_nvidia`. Verificado: `cargo test` (67) y `clippy --all-targets -- -D warnings` en verde en Windows.

<a id="err-25"></a>
### ERR-25 · La búsqueda de drivers de Intel nunca funcionó: el servicio devuelve un ZIP, no JSON
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: recorrido de la pestaña Drivers (25/11) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: la búsqueda completa siempre avisa «Intel: … Respuesta inesperada del servicio de drivers». `https://dsadata.intel.com/data/en`
  responde `200 application/zip` (147 KB): los datos del cliente Driver & Support Assistant (`DSARules*.dll` con las reglas,
  `software-configurations.json`, `os.json`, `system-gather.xml`…). `check_intel_updates` lo parsea como JSON, falla siempre y nunca
  ofreció un paquete. El único catálogo de paquetes del ZIP (`software-configurations.json`) tiene 34 entradas y la primera es un driver
  de gráficos de 2013 para Windows 7/Vista: la lógica real de DSA vive en las DLL de reglas, que OtterSwiss no puede ni debe ejecutar.
  `SYS-27` (emparejamiento del JSON) y la parte de Intel de `TST-02` describen código que nunca corre.
- **Dónde**: `src/core/drivers/vendor/intel.rs`.
- **Propuesta**: quitar la fuente Intel (los drivers de Intel siguen llegando por Windows Update y el Catálogo de Microsoft) o, si se
  quiere conservar, otro origen documentado. Decide el autor.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): por decisión del autor, sin una fuente oficial legible por máquina se quita la fuente Intel (no se encontró ninguna: solo catálogos de terceros que son copias de un momento). Fuera `vendor/intel.rs`, el camino ZIP de `install.rs` (`install_vendor_zip`, `find_installer_in_dir`) y el campo `is_zip_inf`; los drivers de Intel llegan por Windows Update y el Catálogo de Microsoft. Verificado: `cargo test` (70 + 2), `clippy --all-targets -- -D warnings` y `fmt --check` en verde.

<a id="err-24"></a>
### ERR-24 · Argumentos silenciosos, versión e IDs de la Store dudosos en el catálogo nuevo
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: auditoría v4.2.0 · **Evidencia**: inferido (conocimiento externo; verificar en VM) · **Estado**: Resuelto
- **Qué pasa**: Moonlight usa `/S` pero su instalador es WiX Burn (`/quiet`): abriría la UI y esperaría hasta el timeout. GOG está como
  `Evergreen` con URL fija 2.0.75.1: la UI dice «última» y es falso. IDs msstore sospechosos: Calculadora `9WZDNCRFJ364` (la
  Calculadora es `9WZDNCRFHVN5`), Fotos `9NBLGGH42THS`, Enlace Móvil `9NBLGGH4S547`.
- **Dónde**: `src/core/store/app_store.rs` (entradas citadas).
- **Propuesta**: verificar cada uno con `winget show --id X --source msstore` y probar los instaladores en una VM.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): IDs de la Store corregidos según listas de la comunidad: Calculadora `9WZDNCRFHVN5` (el anterior era Skype), Fotos `9WZDNCRFJBH4`, Enlace Móvil `9NMPJ99VJBWV`. Faltan los argumentos silenciosos de Moonlight y la versión de GOG, que piden una VM. Verificado: `cargo test` (67) y `clippy --all-targets -- -D warnings` en verde en Windows.
- **Cierre parcial** (2026-11-25): con la tienda por winget (`SEC-35`), los argumentos silenciosos y la versión salen del manifiesto del repositorio (Moonlight es un Burn con sus argumentos; GOG Galaxy, la última versión), no del catálogo. Falta probar una instalación real en una VM.
- **Cierre final** (2026-11-26): probado en la VM de Hyper-V con `tests/vm_sistema.rs` (`paso_8_tienda`, winget 1.29): 7-Zip por equipo y Playnite por usuario se instalan y aparecen, cancelar VLC a mitad devuelve `Cancelled` sin dejarlo registrado y 7-Zip se quita con su desinstalador. De ahí salió `ERR-27`. Quitar un driver de cada camino y el proxy de máquina no se probaron: la VM no tiene hardware con drivers de fabricante.

<a id="con-03"></a>
### CON-03 · Windows Update se consulta e instala sin plazo ni cancelación
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: auditoría v4.2.0 · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: `Search`, `Download` e `Install` de WUA son síncronos; `install_driver_updates` repite la búsqueda online. La pestaña
  queda deshabilitada minutos sin botón de cancelar. (COM está bien: STA en hilo propio y `CoUninitialize` emparejado.)
- **Dónde**: `src/core/drivers.rs:897-1017`, `1034-1197`; `src/ui/views/drivers.rs:88-161`.
- **Propuesta**: `BeginSearch`/`EndSearch` con cancelación y reutilizar los `IUpdate` de la búsqueda.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): la búsqueda de Windows Update corre en su hilo con plazo de 4 minutos: pasado ese tiempo la pestaña deja de esperar y lo informa (la búsqueda solo lee, así que el hilo puede terminar después sin dejar nada a medias). La instalación sigue sin plazo ni cancelación a propósito: cortar una instalación de drivers a mitad es peor que esperar. Tampoco hay botón de cancelar la búsqueda. Verificado: `clippy --all-targets -- -D warnings` en verde.
- **Cierre final** (2026-11-25): la vista muestra «Cancelar» mientras busca. Cada búsqueda lleva su propia bandera: al cancelar, la vista deja de esperar enseguida y queda libre, y lo que devuelva después esa búsqueda se descarta (no pisa a una nueva). En el núcleo, `search_driver_updates` deja de esperar a Windows Update (sondeo cada 250 ms, `CoreError::Cancelled`) y `run_full_scan` corta antes de la fuente siguiente. Descartado reutilizar los `IUpdate` de la búsqueda para instalar: viven en el STA del hilo de búsqueda, que termina, y mantenerlo vivo entre la búsqueda y la instalación agrega un hilo COM propio por un ahorro de segundos. Verificado: test `busqueda_cancelada_no_consulta_fuentes` (cae si la cancelación no se ve), `cargo test` (70), `clippy --all-targets -- -D warnings` y `fmt --check` en verde; en la app sin elevar: buscar, cancelar («Búsqueda cancelada.», botones libres al instante) y buscar de nuevo hasta el final.

<a id="ui-19"></a>
### UI-19 · Error de Windows Update y «no hay actualizaciones» a la vez
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: auditoría v4.2.0 · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: si WUA falla y no hay nada más, aparece el aviso de error junto al banner verde «No se encontraron actualizaciones».
- **Dónde**: `src/ui/views/drivers.rs:127-129`, `719-721`.
- **Propuesta**: «sin actualizaciones» solo si no hubo errores.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): fuera el segundo banner «sin actualizaciones»; queda solo el aviso de estado del escaneo, que con un error de Windows Update muestra el error. Verificado: escaneo real en la app sin elevar (un solo aviso) y `clippy --all-targets -- -D warnings` en verde.

<a id="ui-20"></a>
### UI-20 · Apps que nunca aparecen como «Instalada» y Rufus que se «instala» sin instalarse
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: auditoría v4.2.0 · **Evidencia**: observado; DisplayName exactos inferidos · **Estado**: Resuelto
- **Qué pasa**: las 15 UWP se buscan en `Uninstall` del registro, donde la Store no las registra. Python: `Python 3.12.8 (64-bit)` frente
  al prefijo `Python 3.12` deja `.8` y no coincide. Rufus es portable: se ejecuta su GUI como «instalador», el exe se borra y se muestra
  «Listo». Moonlight probablemente tampoco coincide.
- **Dónde**: `src/core/store/app_store.rs:1530-1572`.
- **Propuesta**: UWP con `PackageManager`/`Get-AppxPackage`; prefijo `Python 3.12.`; sacar Rufus o tratarlo como portable; test de
  `display_name_matches` con nombres reales.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): las apps de la Store se detectan por su paquete en el repositorio de AppModel del usuario (`uninstall_display_prefix` es el nombre del paquete, p. ej. `Microsoft.WindowsCalculator`): en esta PC detecta exactamente las 10 que hay. `Python 3.12` coincide con `Python 3.12.8 (64-bit)` (test). Rufus sale del catálogo: es portable y se abría su interfaz como «instalador». Moonlight sin confirmar. Verificado: `cargo test` (67) y `clippy --all-targets -- -D warnings` en verde en Windows.

<a id="ui-21"></a>
### UI-21 · «Instalar (N)» incluye apps que el filtro oculta
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: auditoría v4.2.0 · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: la selección sobrevive al filtro y a la búsqueda, no se limpia tras el lote y deja reinstalar apps ya instaladas.
- **Dónde**: `src/ui/views/tools.rs:448-452`, `460`, `494-507`.
- **Propuesta**: contar e instalar solo lo visible (o mostrar lo oculto) y limpiar al terminar.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): «Instalar (N)» cuenta e instala solo lo visible con la búsqueda y la categoría actuales (`filter_catalog`), y la selección se limpia al encolar el lote. Verificado: `cargo test` (67) y `clippy --all-targets -- -D warnings` en verde en Windows.

<a id="ui-22"></a>
### UI-22 · Temperaturas de GPU o distancias a TjMax mostradas como CPU
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: auditoría v4.2.0 · **Evidencia**: lógica confirmada; nombres de LHM inferidos · **Estado**: Resuelto
- **Qué pasa**: `is_cpu_sensor_name` acepta «GPU Core» (contiene `core`) y «CPU Core #n Distance to TjMax» (tipo Temperature, valor
  1-125): se muestran como «CPU (LibreHardwareMonitor)».
- **Dónde**: `src/core/hardware/sensors/wmi.rs:144-175`.
- **Propuesta**: filtrar por `Identifier`/`Parent` (`/intelcpu/`, `/amdcpu/`) y excluir «Distance». Test con nombres reales.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): `is_cpu_temperature` decide por `Identifier` (`/amdcpu/`, `/intelcpu/`), descarta «Distance to TjMax» y, sin `Identifier`, lo que diga «GPU». Test `sensor_gpu_no_cuenta_como_cpu`. Verificado: `cargo test` (67) y `clippy --all-targets -- -D warnings` en verde en Windows.

<a id="arq-05"></a>
### ARQ-05 · La vista de drivers detecta el reinicio buscando una palabra en el mensaje
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: auditoría v4.2.0 · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: `msg.contains("Reinicio") || msg.contains("Reboot")` sobre un texto que arma el core en español; «Reboot» nunca se
  produce y cualquier cambio de redacción rompe el aviso. El instalador de fabricante se lanza sin esperar y el aviso dice «iniciado»
  como si fuera éxito.
- **Dónde**: `src/ui/views/drivers.rs:619-621`; `src/core/drivers.rs:1668-1678`.
- **Propuesta**: devolver `DriverInstallOutcome { Installed { reboot_required }, InstallerLaunched }` (ver `AR-26` de PRACTICAS).
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): `install_catalog_driver` e `install_vendor_update` devuelven `DriverInstallReport` con `reboot_required` (códigos 3010/1641); la vista ya no busca palabras en el mensaje. El instalador de fabricante ahora se espera, así que el aviso dice «terminado» con su resultado real. Verificado: `cargo test` (67) y `clippy --all-targets -- -D warnings` en verde en Windows.

<a id="tst-02"></a>
### TST-02 · El código nuevo de drivers, tienda y sensores no tiene tests
- **Afecta**: Desarrollador · **Severidad**: Media · **Origen**: auditoría v4.2.0 · **Evidencia**: observado · **Estado**: Resuelto
- **Qué pasa**: `short_hw_id`, `extract_ven_dev`, `is_version_newer`, `friendly_gpu_version`, el parser HTML del Catálogo,
  `collect_intel_matches` e `is_cpu_sensor_name` no tienen ni un test, ni hay un test invariante del catálogo (verificación, hosts de
  GitHub, IDs únicos) que habría atrapado ERR-16 y ERR-17.
- **Dónde**: `src/core/drivers.rs`; `src/core/store/app_store.rs:1711-1746`; `src/core/hardware/sensors/wmi.rs`.
- **Propuesta**: ver `CL-22` de PRACTICAS.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): tests de los códigos de winget, de las invariantes del catálogo y de la cadena Authenticode. Faltan los parsers de drivers y el sensor. Verificado: `cargo test` (60) y `clippy --all-targets -- -D warnings` en verde en Windows; sin probar instalando en una VM.
- **Cierre** (2026-11-25, rama `auditoria/buenas-practicas`): tests de IDs de hardware, versiones, versión de NVIDIA, GUID y enlace del CAB, sensores de LHM, códigos de winget, invariantes del catálogo, cadena Authenticode y detección de Python; prueba en vivo del Catálogo. Falta `collect_intel_matches` (`SYS-27`, formato desconocido). Verificado: `cargo test` (67) y `clippy --all-targets -- -D warnings` en verde en Windows.
- **Cierre final** (2026-11-25): lo que faltaba era `collect_intel_matches`, que se quitó con la fuente Intel (`ERR-25`).

<a id="err-26"></a>
### ERR-26 · El Debloater reporta fallo al quitar una app que sí se quitó
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: prueba `vm_sistema` en la VM de Hyper-V (26/11) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: en Windows 11 25H2, `Remove-AppxPackage -AllUsers` ya desaprovisiona el paquete; la llamada siguiente a `Remove-AppxProvisionedPackage` falla con 0x80070003 («The system cannot find the path specified»). La app desaparecía pero el informe decía «fallo» y el contador de errores subía.
- **Dónde**: `src/core/debloat/mod.rs` (bucle de `provisioned_names`).
- **Cierre** (2026-11-26, rama `auditoria/buenas-practicas`): el desaprovisionado solo corre si `Get-AppxProvisionedPackage -Online` aún lista el paquete exacto. Verificado en la VM: `paso_2_debloater` quita `Microsoft.BingWeather` con «Eliminada para todos los usuarios y desaprovisionada» y las 7 pruebas de `vm_sistema` pasan; `cargo fmt --check` y `clippy --all-targets -- -D warnings` en verde.

<a id="err-27"></a>
### ERR-27 · Con el winget de fábrica de Windows 11 la tienda falla con un código de firma
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: prueba de la tienda en la VM de Hyper-V (26/11) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: Windows 11 Enterprise 25H2 recién instalado trae App Installer 1.21 (winget 1.6), cuyo `winget.exe` no lleva firma incrustada. `machine_winget` lo rechaza con «WinVerifyTrust rechazó la firma (código 0x800B0100)», sin decir qué hacer. El rechazo es correcto (SEC-31: solo se ejecuta un winget verificado); el mensaje no.
- **Dónde**: `src/core/store/winget.rs` (`machine_winget`).
- **Cierre** (2026-11-26, rama `auditoria/buenas-practicas`): se mantiene el rechazo y el error de firma ahora explica la causa (App Installer desactualizado) y cómo arreglarlo. Verificado en la VM: con App Installer 1.29 (firma válida) la prueba `paso_8_tienda` instala 7-Zip (equipo) y Playnite (usuario), cancela VLC a mitad sin dejarlo registrado y quita 7-Zip: 0 fallos. El camino por usuario necesita la sesión de escritorio (la prueba corre como tarea interactiva): por PowerShell Direct no hay Explorador y falla con «No se encontró el Explorador de escritorio», que es el comportamiento esperado de `SEC-17`.

<a id="ui-23"></a>
### UI-23 · Al ancho mínimo de la ventana la barra de pestañas tapa «Sensores»
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: recorrido de la interfaz sin elevar (26/11) · **Evidencia**: confirmado (captura a 959 px de ancho, 96 ppp) · **Estado**: Resuelto
- **Qué pasa**: con la ventana en su mínimo (960 px) las nueve pestañas no caben ni en español («Sensores» fuera) ni en inglés («Sensors» cortado). `TE-15` dejó `overflow-x: auto` pero sin barra visible, así que la última pestaña solo se alcanza con la rueda del mouse y nada avisa de que existe.
- **Dónde**: `assets/main.css` (media query de `max-width: 1150px`).
- **Cierre** (2026-11-26, rama `auditoria/buenas-practicas`): a ≤1150 px también se oculta el nombre «OtterSwiss» junto a la versión (queda el logo). Verificado a 959 px: las nueve pestañas caben en español e inglés, en los temas Oscuro, Claro y Tokyo Night.

<a id="ui-24"></a>
### UI-24 · Tres acciones que deshacen cambios del sistema no piden confirmación
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: revisión de las vistas en el rediseño (`TE-30`, 26/11) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: «Revertir cambios» (Inicio), «Revertir registro» (Debloater) y «Quitar» el menú contextual (Herramientas) se
  ejecutaban al primer clic. Las tres cambian el sistema; un clic accidental revierte todo el perfil aplicado.
- **Dónde**: `src/ui/views/dashboard.rs`, `debloater.rs`, `tools.rs`.
- **Cierre** (2026-11-26, rama `auditoria/buenas-practicas`): cada una abre un `ConfirmDialog` que dice qué se restaura o se
  quita y qué se conserva; instalar el menú sigue sin confirmación. Verificado en la app: «Revertir cambios» muestra el diálogo y
  «Cancelar» no hace nada. `cargo test` y `clippy -D warnings` en verde.

<a id="ui-25"></a>
### UI-25 · Archivos termina sin la ruta del resultado ni forma de abrirla
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: revisión de las vistas en el rediseño (`TE-30`, 26/11) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: al comprimir o extraer solo aparecía un texto; para ver el resultado había que buscar la carpeta a mano (y al
  extraer el destino puede ser «nombre (2)», distinto del escrito).
- **Dónde**: `src/ui/views/archiver.rs`.
- **Cierre** (2026-11-26): el resultado es un `InfoBar` de éxito con el destino real y «Abrir carpeta»
  (`sys_tools::open_folder_in_explorer`, el mismo de la mini ventana). Verificado en la app comprimiendo una carpeta de prueba.

<a id="con-04"></a>
### CON-04 · Cancelar la búsqueda de drivers libera la vista mientras la búsqueda sigue
- **Afecta**: Usuario · **Severidad**: Baja · **Origen**: revisión de las vistas en el rediseño (`TE-30`, 26/11) · **Evidencia**: confirmado en el código · **Estado**: Resuelto
- **Qué pasa**: «Cancelar» dejaba la vista libre al instante aunque el hilo de búsqueda seguía hasta su siguiente punto de
  control; se podía lanzar otra búsqueda (dos consultas a Windows Update a la vez) o instalar con la anterior todavía viva.
- **Dónde**: `src/ui/views/drivers.rs` (`on_cancel_scan` y el `spawn` de `on_full_scan`).
- **Cierre** (2026-11-26): al cancelar se avisa «Cancelando la búsqueda…» y la vista sigue ocupada hasta que el hilo termina;
  recién ahí muestra «búsqueda cancelada» y se libera. Verificado en la app: buscar y cancelar deja «Búsqueda cancelada» con los
  botones activos de nuevo. `cargo test` y `clippy -D warnings` en verde.

<a id="ui-26"></a>
### UI-26 · Controles multimedia del reproductor no reaparecen al mover el mouse en pantalla completa / maximizado
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: prueba manual en `otterswiss-player.exe` (2026-12-05) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: cuando `OtterSwiss Player` oculta los controles en pantalla completa (o tras maximizar/cambiar tamaño), mover el ratón sobre el vídeo no vuelve a mostrar el dock inferior. `VideoChildWindow` (`WS_CHILD` con `HWND_TOP`) intercepta los eventos del cursor por encima del WebView y `MOUSE_MOVE` de `mpv` no despierta el dock de forma fiable.
- **Dónde**: `src/core/player/host.rs` (`cursor_inside_window`) y `src/ui/views/player_shell.rs` (`use_future`).
- **Cierre** (2026-12-05): añadido `cursor_inside_window(hwnd)` en `host.rs` (`GetCursorPos` + `GetWindowRect`) consultado en el bucle de `use_future` de `player_shell.rs` junto con detección de cambio de tamaño de ventana. Verificado con `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --test indicadores` y `cargo build --bin otterswiss-player`.

<a id="sys-28"></a>
### SYS-28 · Menú contextual de Windows no incluía «Reproducir con OtterSwiss» desde la app ni asociaba formatos en el instalador
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: reporte del usuario en v7.1.0 (2026-12-05) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: al activar el menú contextual desde la aplicación (`src/core/context_menu.rs`), `MENU_ENTRIES` solo registraba abrir/comprimir/extraer con `otter_swiss.exe` y omitía por completo `SystemFileAssociations\video\shell\OtterSwissPlayer` (`otterswiss-player.exe`) y `OtterSwissAudio`. Además, `installer/otterswiss.iss` no declaraba `ChangesAssociations=yes` ni `Applications\otterswiss-player.exe` (`SupportedTypes` y `OpenWithList`) para forzar el refresco del Explorador.
- **Dónde**: `src/core/context_menu.rs` (`MENU_ENTRIES`, `install`), `installer/otterswiss.iss` (`[Setup]`, `[Registry]`).
- **Prevención y cierre** (2026-12-05, v7.1.1): añadida la variante `SiblingExe::{Main, Player, Audio}` en `context_menu.rs` para registrar `OtterSwissPlayer` (video) y `OtterSwissAudio` (audio y carpetas) cuando existen junto al ejecutable; añadido `ChangesAssociations=yes` y entradas `Applications\otterswiss-player.exe` / `OpenWithList` en `otterswiss.iss`. Añadido test de regresión `el_menu_incluye_reproductor_de_video_y_audio` para que no vuelva a omitirse. Verificado con `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test --lib core::context_menu`, `indicadores` y `temas`.

<a id="ui-27"></a>
### UI-27 · Panic `invalid key` en Monitor → Conexiones de red al haber múltiples conexiones con mismo protocolo, dirección local y PID
- **Afecta**: Usuario · **Severidad**: Alta · **Origen**: reporte con captura del usuario en `Monitor` (2026-12-05) · **Evidencia**: confirmado (`dioxus-core-0.7.10\src\diff\mod.rs:44`) · **Estado**: Resuelto
- **Qué pasa**: `ConnectionTableRow` usaba `key: "{c.protocol:?}-{c.local_addr}-{c.pid}"`, que colisiona cuando Windows reporta varias conexiones TCP/UDP salientes o en `TIME_WAIT` desde la misma IP/puerto local y el mismo PID (misma `local_addr`, distinta `remote_addr`), provocando un panic `invalid key` en Dioxus al abrir o refrescar **Conexiones de red**.
- **Dónde**: `src/ui/views/monitor.rs` (`ConnectionTableRow`, `connection_row_key`).
- **Prevención y cierre** (2026-12-05, v7.2.1): añadida la función `connection_row_key(idx, &conn)` que antepone el índice de fila (`{idx}-{protocol:?}-{local_addr}-{pid}`) garantizando claves únicas aunque coincidan protocolo, puerto local y PID, más el test de regresión `connection_row_key_es_unico_con_duplicados`. Verificado con `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --lib ui::views::monitor`, `indicadores` y `temas`.

<a id="ui-28"></a>
### UI-28 · Oscilación de velocidad (~2× / ralentización) y desfase de audio en `OtterSwiss Player`
- **Afecta**: Usuario · **Severidad**: Alta · **Origen**: prueba del usuario en v7.2.1 (2026-12-06) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: `player_shell.rs` combinaba `swapchain-depth=3`, `video-sync-max-video-change=5`, `interpolation-threshold=-1.0` (al cambiar modos) y `tscale=sphinx` por defecto en `vo=gpu-next` sobre `WS_CHILD`. Al encolar 3 frames en el swapchain con el escalador temporal pesado, el lazo `display-resample` oscilaba (ralentización seguida de ráfagas ~2× para alcanzar el reloj) y desfasaba el audio al faltar `autosync`.
- **Dónde**: `src/ui/views/player_shell.rs` (`PlayerEngine::start`, `set_smooth`, `apply_gpu_tscale`).
- **Prevención y cierre** (2026-12-06): eliminado `swapchain-depth=3`, limitado `MPV_VIDEO_SYNC_MAX_CHANGE = "1"`, añadido `MPV_AUTOSYNC = "30"`, fijado `MPV_INTERPOLATION_THRESHOLD = "0.01"` en arranque y `apply_gpu_tscale`, y cambiado el modo por defecto `OtterMotion` a `tscale=mitchell` con test de regresión `av_sync_opciones_seguras`. Verificado con `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --lib ui::views::player_shell` y `cargo build --bin otterswiss-player`.

<a id="ui-29"></a>
### UI-29 · `OtterMotion` seguía acelerando y desfasando el audio por usar `video-sync=display-resample` en `WS_CHILD`
- **Afecta**: Usuario · **Severidad**: Alta · **Origen**: prueba del usuario en v7.2.3 (2026-12-06) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: incluso con `video-sync-max-video-change=1` y `tscale=mitchell`, `video-sync=display-resample` sobre una ventana `WS_CHILD` (`wid`) sigue remuestreando la velocidad de vídeo/audio cuando fluctúa el refresco de DWM o el shader `OtterMotionFg`, generando aceleraciones y desfase progresivo de audio.
- **Dónde**: `src/ui/views/player_shell.rs` (`PlayerEngine::start`, `set_smooth`, `apply_gpu_tscale`).
- **Prevención y cierre** (2026-12-06): `OtterMotion` y el arranque del reproductor ahora usan `video-sync=audio` (`MPV_VIDEO_SYNC_DEFAULT = "audio"`) con `interpolation=no` manteniendo el shader `OtterMotionFg`, y los modos `Gpu*` explícitos usan `video-sync=display-vdrop` (que nunca altera la velocidad del audio). Actualizado el test de regresión `av_sync_opciones_seguras`. Verificado con `cargo fmt`, `cargo clippy --all-targets -- -D warnings`, `cargo test --lib ui::views::player_shell`, `cargo test --test temas` y `cargo build --bin otterswiss-player`.

<a id="ui-30"></a>
### UI-30 · Extractor FLAC fallaba con «Canales de audio desconocidos» en ciertos `.mp4`
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: prueba del usuario en v7.3.0 (2026-12-06) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: al abrir ciertos `.mp4` con `symphonia`, `params.channels` o `params.sample_rate` pueden venir como `None` a nivel de contenedor antes de decodificar, haciendo que `open_symphonia_audio` devolviera un error fatal en lugar de activar el respaldo PCM con `libmpv-2.dll`.
- **Dónde**: `src/core/player/extractor.rs` (`open_symphonia_audio`).
- **Prevención y cierre** (2026-12-06): cuando `channels` o `sample_rate` faltan en `symphonia`, ahora devuelve `"UNSUPPORTED_CODEC"` para que `extract_audio_range` utilice automáticamente `extract_with_mpv_pcm`. Verificado con `cargo fmt`, `cargo clippy --bin otterswiss-player -- -D warnings` y `cargo build --bin otterswiss-player` en v7.3.1.

<a id="ui-31"></a>
### UI-31 · `OtterMotion FG` operaba sobre un solo fotograma con `interpolation=no` y el suavizado por defecto no se aplicaba al iniciar
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: revisión técnica de `OtterSwiss Player` (2026-12-26) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: `SmoothMode::OtterMotion` y los presets `OtterMotionFg`, `OtterMotionPlusFsr` y `OtterMotionPlusAnime4k` se presentaban como generación de fotogramas, pero los shaders GLSL solo filtraban el fotograma actual sin acceso al fotograma previo/siguiente y con `interpolation=no`. Además, los modos GPU mantenían presets sobrantes (`Linear`, `Bicubic`, `Sphinx`) y el modo GPU por defecto (`Oversample`) no se aplicaba en `mpv` al arrancar (`interpolation=yes`, `video-sync=display-vdrop`, `tscale=oversample`).
- **Dónde**: `src/core/player/shaders.rs`, `src/ui/views/player_shell.rs` (`SmoothMode`, `EngineRuntime::start`, `set_smooth`, `activate_rife_ncnn`), `README*.md`, `docs/STORE-LISTINGS.md`.
- **Prevención y cierre** (2026-12-26): eliminados `SmoothMode::OtterMotion`, los 3 presets de `OtterMotion` y sus 3 shaders GLSL (`OTTERMOTION_*`); eliminados `Linear`, `Bicubic` y `Sphinx` dejando `Off`, `GPU Oversample` (defecto aplicado al iniciar `mpv` con `video-sync=display-vdrop`, `interpolation=yes` y `tscale=oversample`, sin `display-resample`), `GPU Mitchell` y `RIFE NCNN`; actualizados fallbacks (`from_key`, RIFE no instalado → `GpuOversample`) y los 8 README + `docs/STORE-LISTINGS.md`. Tests de regresión: `presets_shaders_sin_ottermotion`, `av_sync_opciones_seguras`, `ciclo_tecla_i_y_fallbacks_smooth`. Verificado en entorno Linux: `cargo fmt --check`, `tests/indicadores.rs` (2/2), `tests/temas.rs` (2/2) y los 10 tests unitarios de lógica pura compilados con `rustc --edition 2024 -D warnings --test`; pendiente de confirmar compilación/clippy/test completos y prueba manual >10 min en Windows o CI.

<a id="ui-32"></a>
### UI-32 · La tecla `I` (`toggle-smooth`) llamaba a `set_smooth` sin confirmación e incluía `RifeNcnn` en el ciclo
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: revisión técnica de `OtterSwiss Player` (2026-12-26) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: en `handle_client_message`, `"toggle-smooth"` llamaba a `self.set_smooth(self.state.smooth.next())` directamente en lugar de `self.request_smooth(...)`, y `SmoothMode::next()` recorría hasta `RifeNcnn`. Así, pulsar `I` desde `mpv` podía activar el estado `RifeNcnn` sin mostrar el `ConfirmDialog` de advertencia.
- **Dónde**: `src/ui/views/player_shell.rs` (`SmoothMode::next`, `handle_client_message`).
- **Prevención y cierre** (2026-12-26): `SmoothMode::next()` ahora cicla solo `Off → GpuOversample → GpuMitchell → Off` (y `RifeNcnn → Off`), y `"toggle-smooth"` invoca `self.request_smooth(self.state.smooth.next())`; `RifeNcnn` solo es seleccionable desde el desplegable con confirmación. Test de regresión: `ciclo_tecla_i_y_fallbacks_smooth`. Verificado en entorno Linux (`cargo fmt --check`, `indicadores.rs`, test unitario); pendiente de confirmar build/clippy completos en Windows o CI.

<a id="err-28"></a>
### ERR-28 · `rife.rs` redondeaba `target_fps`, aplicaba `clamp` sobre la tasa y no forzaba CFR en VFR, desfasando el audio
- **Afecta**: Usuario · **Severidad**: Alta · **Origen**: revisión técnica de `OtterSwiss Player` (2026-12-26) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: `run_rife_pipeline` calculaba `(source_fps.clamp(12.0, 120.0) * 2.0).round()`, redondeando `47.952` a `48` (desfase ~0,1 % acumulativo respecto al audio), alterando la duración cuando la tasa original queda fuera de `12..=120`, y extrayendo fotogramas sin `-fps_mode cfr -r <fps>`, lo que desincroniza vídeos VFR.
- **Dónde**: `src/core/player/rife.rs` (`RationalFps`, `build_extract_args`, `build_encode_args`, `run_rife_pipeline`).
- **Prevención y cierre** (2026-12-26): añadido `RationalFps` con fracciones exactas (`24000/1001 → 48000/1001`, `30000/1001 → 60000/1001`, `60000/1001 → 120000/1001`, y tasas arbitrarias como `10`, `144`, `23.5` sin `clamp` que altere la duración); extracción mediante `-fps_mode cfr -r <src_fps>` y ensamblado con `-framerate <target_fps>`. Test de regresión: `fps_racional_exacto_y_extraccion_cfr`. Verificado en entorno Linux (`cargo fmt --check`, `indicadores.rs`, test unitario con `rustc -D warnings`); pendiente de confirmar build/clippy completos en Windows o CI.

<a id="err-29"></a>
### ERR-29 · Procesos RIFE/FFmpeg sin Job Object `KILL_ON_JOB_CLOSE`, no cancelables en extracción/ensamblado, sin limpieza de temporales huérfanos ni chequeo de espacio
- **Afecta**: Usuario, Sistema · **Severidad**: Alta · **Origen**: revisión técnica de `OtterSwiss Player` (2026-12-26) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: (1) Al cerrar el reproductor, `EngineRuntime::drop` no cancelaba `rife_cancel` ni terminaba `rife-ncnn-vulkan`/`ffmpeg` mediante un Job Object con `KILL_ON_JOB_CLOSE`, dejando procesos huérfanos consumiendo GPU/CPU. (2) La extracción y el ensamblado usaban `Command::output()` bloqueante, impidiendo cancelar esas fases. (3) Carpetas temporales `otterswiss_rife_*` de ejecuciones caídas nunca se limpiaban. (4) No se estimaba ni verificaba el espacio libre en disco antes de extraer miles de JPG.
- **Dónde**: `src/core/platform/process.rs` (`ChildJob`, `is_process_alive`), `src/core/platform/safe_fs.rs` (`available_disk_space`), `src/core/player/rife.rs` (`cleanup_stale_rife_dirs_in`, `estimate_rife_space_bytes`, `check_rife_disk_space`, `run_cancellable_child`), `src/ui/views/player_shell.rs` (`EngineRuntime::drop`, `CancelRife`, `activate_rife_ncnn`).
- **Prevención y cierre** (2026-12-26): añadido `ChildJob` (`JobObject` con `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`) asignado a `ffmpeg` y `rife-ncnn-vulkan` y terminado en `EngineRuntime::drop` y `CancelRife`; extracción, RIFE y ensamblado unificados en `run_cancellable_child` (`spawn` + `try_wait` + `Stdio::null()`); limpieza previa de carpetas `otterswiss_rife_*` de PIDs muertos (`is_process_alive`); estimación y validación previa de espacio libre (`GetDiskFreeSpaceExW`) diferenciando mismo volumen vs volúmenes distintos. Test de regresión: `limpia_temporales_huerfanos_y_valida_espacio_disco`. Verificado en entorno Linux (`cargo fmt --check`, `indicadores.rs`, test unitario con `rustc -D warnings`); pendiente de confirmar build/clippy/pruebas Win32 en Windows o CI.

<a id="err-30"></a>
### ERR-30 · La salida RIFE en `.mp4` descartaba subtítulos y adjuntos del contenedor original
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: revisión técnica de `OtterSwiss Player` (2026-12-26) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: `unique_rife_output_path` generaba `.mp4` y el ensamblado de `ffmpeg` solo mapeaba `0:v:0` y `1:a?`, descartando todas las pistas de subtítulos (`ASS`, `SRT`, `PGS`, `mov_text`) y adjuntos de fuentes del vídeo original.
- **Dónde**: `src/core/player/rife.rs` (`unique_rife_output_path`, `parse_subtitle_codecs`, `build_encode_args`).
- **Prevención y cierre** (2026-12-26): `unique_rife_output_path` ahora genera `.mkv` y `build_encode_args` mapea `0:v:0`, `1:a?`, `1:s?` y `1:t?`, copia audio/subtítulos (`-c:a copy`, `-c:s copy`) y adjuntos, y aplica `-c:s:<idx> srt` a cada pista `mov_text` detectada. Tests de regresión: `salida_rife_conserva_carpeta_y_nombre` (actualizado a `.mkv`) y `ensamblado_mkv_copia_subtitulos_adjuntos_y_convierte_mov_text`. Verificado en entorno Linux (`cargo fmt --check`, `indicadores.rs`, tests unitarios con `rustc -D warnings`); pendiente de confirmar build/clippy completos en Windows o CI.

<a id="err-31"></a>
### ERR-31 · RIFE offline no limpia temporales huérfanos al abrir el reproductor, puede dejar MKV incompleto al cerrar y estima espacio sin muestra real
- **Afecta**: Usuario, Sistema · **Severidad**: Media · **Origen**: revisión técnica de `OtterSwiss Player` (2026-12-26) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: (1) Las carpetas `otterswiss_rife_*` de procesos muertos solo se borraban al lanzar una nueva interpolación RIFE, no al abrir el reproductor. (2) Al cerrar la ventana del reproductor durante el ensamblado, `EngineRuntime::drop` terminaba el Job pero no garantizaba el borrado inmediato del `.mkv` incompleto si el proceso salía antes que el hilo secundario. (3) La estimación de espacio usaba una constante fija por píxel (`pixels / 5`) que sobreestima o subestima frente al tamaño real de fotogramas de cada vídeo.
- **Dónde**: `src/core/player/rife.rs`, `src/ui/views/player_shell.rs` (`EngineRuntime::start`, `EngineRuntime::drop`, `CancelRife`, `activate_rife_ncnn`).
- **Prevención y cierre** (2026-12-26): `EngineRuntime::start` invoca `cleanup_stale_rife_dirs()` al abrir el reproductor (limpiando también directorios `otterswiss_rife_<pid>_sample`); `activate_rife_ncnn` registra la ruta del `.mkv` en curso en `rife_output_path` y tanto `CancelRife` como `EngineRuntime::drop` y la rama `Err` del hilo invocan `cleanup_incomplete_rife_artifacts(...)` para eliminar el `.mkv` incompleto y los temporales; `probe_sample_frame_bytes` extrae hasta 8 fotogramas reales (cancelables y dentro de `ChildJob`) para calcular el tamaño promedio real en `estimate_rife_space_bytes` (con respaldo por resolución si la muestra falla). Verificado en CI `windows-latest` (run `51943475142`, commit `f612d43`): `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --all-targets --features ms-store -- -D warnings`, `cargo test --locked`, `cargo test --locked --features ms-store`, MSRV `1.93` y `cargo deny check` en verde.

<a id="ui-33"></a>
### UI-33 · Resultado RIFE offline reproducido sin Oversample y falta de modo RIFE en vivo con protección de ritmo/HDR
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: revisión técnica de `OtterSwiss Player` (2026-12-26) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: (1) Al terminar RIFE offline, `drain_rife_results` ponía `interpolation=no` y `video-sync=audio`, en lugar de reproducir el `.mkv` 2× con `GPU Oversample` (`display-vdrop`) para igualar el refresco del monitor sin *judder*. (2) Faltaba un modo `RIFE en vivo` por VapourSynth dentro de `mpv` que no escriba en disco, cargando `VSScript.dll` solo desde `<exe>\vs\` con `LoadLibraryExW`, protegiendo vídeos HDR y revirtiendo automáticamente a `Oversample` si el filtro falla o la GPU no sostiene el ritmo.
- **Dónde**: `src/core/player/rife_live.rs`, `src/core/player/rife_live.vpy`, `src/ui/views/player_shell.rs`, `src/ui/i18n/multimedia.rs`, `scripts/ensure-vapoursynth.ps1`, `scripts/test-rife-live.ps1`, `installer/otterswiss.iss`, `.github/workflows/release.yml`, `THIRD_PARTY_NOTICES.md`, `licenses/`.
- **Prevención y cierre** (2026-12-26): `drain_rife_results` y `set_smooth(SmoothMode::RifeNcnn)` aplican ahora `GPU Oversample` (`video-sync=display-vdrop`, nunca `display-resample`); integrado `SmoothMode::RifeLive` con `LoadedVsRuntime` (`load_verified_vsscript` precargando `python312.dll`, `python3.dll` y `vsscript.dll` verificados bajo `<exe>\vs\` mediante `LoadLibraryExW`, sin `std::env::set_var`), `rife_live.vpy` (`misc.SCDetect` → `RGBS` → `core.rife.RIFE(factor_num=2, sc=True)` → `YUV420P10` respetando matriz vía `user-data`), `hwdec=auto-copy-safe` + `Oversample` mientras está activo y `hwdec=auto-safe` al salir, botón toggle `720p` en el dock, bloqueo en vídeos HDR (`is_hdr_video`), watchdog (`RifeLiveWatchdog`) con retorno automático a `Oversample`, tecla `I` intacta (`Off → Oversample → Mitchell → Off`), scripts con hashes fijados (`ensure-vapoursynth.ps1`, `test-rife-live.ps1`), empaquetado en `otterswiss.iss`/`release.yml` y avisos/licencias en `THIRD_PARTY_NOTICES.md` y `licenses/`. Verificado en CI `windows-latest` (run `51943475142`, commit `f612d43`): `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --all-targets --features ms-store -- -D warnings`, `cargo test --locked`, `cargo test --locked --features ms-store`, MSRV `1.93` y `cargo deny check` en verde, más prueba funcional de `rife_live.vpy` con mock VapourSynth. Pendiente en equipo real con GPU: benchmark RX 5600 XT (`scripts/test-rife-live.ps1`) y prueba manual >10 min (audio, saltos, pausa, cierre y `%TEMP%` sin crecimiento).

<a id="err-32"></a>
### ERR-32 · `RifeLiveWatchdog` y `test-rife-live.ps1` dependen de `estimated-vf-fps`, que permanece en 47,95 aunque la GPU no dé abasto
- **Afecta**: Usuario · **Severidad**: Alta · **Origen**: prueba en equipo real de `OtterSwiss Player` v7.8.0 (2026-12-26) · **Evidencia**: observado en ejecución real · **Estado**: Resuelto
- **Qué pasa**: `mpv` mantiene `estimated-vf-fps` en la tasa nominal de salida del filtro VapourSynth (por ejemplo `47,95` para un vídeo `23,976 fps × 2`) incluso cuando la GPU no consigue sostener el ritmo en tiempo real. Como `RifeLiveWatchdog` evaluaba `estimated-vf-fps < target_fps * 0.88` y además condicionaba las ráfagas de `frame-drop-count` a `estimated-vf-fps < target_fps * 0.95`, nunca revertía a `GPU Oversample` ante sobrecarga real, y `scripts/test-rife-live.ps1` daba falso positivo por la misma métrica.
- **Dónde**: `src/core/player/rife_live.rs` (`RifeLiveWatchdog`, `WatchdogSample`), `src/ui/views/player_shell.rs` (`activate_rife_live`, `poll_rife_live_watchdog`), `scripts/test-rife-live.ps1`.
- **Prevención y cierre** (2026-12-26): eliminado por completo `estimated-vf-fps` de `RifeLiveWatchdog`, `poll_rife_live_watchdog` y del criterio de `scripts/test-rife-live.ps1`. `RifeLiveWatchdog` ahora recibe `WatchdogSample` (`time-pos`, `duration`, `speed`, `frame-drop-count`, `paused`, `seeking`, `paused-for-cache`/`core-idle`, `eof-reached`, `vf`) y devuelve `WatchdogVerdict::TooSlow` si durante 5 s consecutivos `time-pos` avanza menos del 85 % del tiempo real × `speed` o `frame-drop-count` crece de forma sostenida (sin condición de FPS), excluyendo pausa, saltos (`seeking` y discontinuidades de `time-pos`), buffering y fin de archivo (`eof-reached` o margen final de `duration`). En `scripts/test-rife-live.ps1` el veredicto usa el mismo criterio de avance real con `Stopwatch` y drops sostenidos. Tests de regresión: `watchdog_respeta_calentamiento_y_detecta_fallo_de_filtro`, `watchdog_dispara_si_time_pos_avanza_menos_del_85_por_ciento_con_speed`, `watchdog_dispara_por_drops_sostenidos_sin_condicion_de_fps`, `watchdog_ignora_pausa_saltos_buffering_y_fin_de_archivo`. Verificado en CI `windows-latest` (run `51989004511`, commit `26077f1`): `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo clippy --all-targets --features ms-store -- -D warnings`, `cargo test --locked`, `cargo test --locked --features ms-store`, MSRV `1.93` y `cargo deny check` en verde. Pendiente de re-probar en GPU real con `scripts/test-rife-live.ps1`.

<a id="err-34"></a>
### ERR-34 - Cierre al inicializar FSR Vulkan en RX 7600
- **Estado**: Resuelto. El 28/12/2026 el primer DLL de CI inicia RIFE nativo sin FSR correctamente; con FSR termina por violación de acceso (0xc0000005), tanto en prueba sintética como en test.mp4 a 810p.
- **Causa candidata verificada en el código NCNN fijado**: su reflector SPIR-V busca un bloque llamado `parameter` para contar las constantes push. El shader usaba `Params`; por tanto el layout no declaraba las siete constantes requeridas por EASU/RCAS.
- **Prevención**: nombrar el bloque según el contrato NCNN, declarar el tamaño de grupo en ambas variantes y verificar el layout reflejado antes de crear el pipeline. **Cierre (28/12/2026)**: DLL de CI del commit 431e104 verificado por SHA-256, 10/10 pruebas adaptativas con FSR; test.mp4 a 810p, 100,1 % de avance, 0 descartes, 20/20 muestras 1080p60. A 900p ya no hay cierre pero persiste sobrecarga (ERR-33).

<a id="err-33"></a>
### ERR-33 — FSR 1.0 no sostiene todavía 1080p60 en RX 7600
- **Estado**: Parcial; 28/12/2026, Experimental Dev 3. El puente D3D11 recibe y devuelve cuadros por memoria de CPU porque el complemento RIFE Vulkan no expone sus texturas. Reducir RGBS a RGB48 mejora el avance, pero todavía hay descartes con FSR.
- **Mitigación**: el reproductor intenta FSR únicamente en el perfil reducido SDR y vuelve a bicúbico a la misma resolución de inferencia si falla o el watchdog detecta sobrecarga, antes de bajar la inferencia.
- **Evidencia y reproducción**: `docs/experimental-dev-3.md`, `scripts/test-rife-live.ps1` y `scripts/test-fsr-quality.py`. No se declara cerrado ni se garantiza tiempo real con FSR.
- **Seguimiento**: integración EASU/RCAS en los VkMat nativos de NCNN/RIFE, sin segunda transferencia CPU/GPU. Medido en RX 7600: 810p cumple la prueba de 20 s, 900p sigue por debajo de tiempo real; ver `docs/rife-vulkan-fsr.md`. Se mantiene parcial por 900p y falta de pruebas prolongadas.

<a id="tst-03"></a>
### TST-03 - Falso positivo cuando mpv omite el filtro
- **Estado**: Resuelto. Detectado el 28/12/2026 en `scripts/test-rife-live.ps1`.
- **Causa**: la presencia del filtro en la propiedad vf y el avance normal del reloj no demuestran que se generan cuadros. Al probar un complemento opcional ausente, mpv reprodujo la fuente a 23,976 FPS y la prueba dio OK.
- **Prevención**: comprobar también tamaño, frecuencia, sincronización y descartes frente a un objetivo conocido. Mantener el avance real como control de rendimiento (ERR-32).
- **Cierre (28/12/2026)**: el control negativo con filtro de paso conservó 23,976 FPS, avance 100 % y cero muestras a 60, y se rechazó. Con RIFE Lite, salida 1920×1080 a 60 FPS en 60/60 muestras y sin descartes en la ventana medida.

<a id="tst-04"></a>
### TST-04 · La integración del archivador RAR bloquea la publicación
- **Afecta**: Desarrollador · **Severidad**: Media · **Origen** CI de v8.1.1 · **Evidencia** observada · **Estado** resuelto.
- Clippy rechaza cuatro accesos con `unwrap` a la cuota y al progreso compartidos, y la impresión del benchmark manual. El indicador de traducción cuenta `if entry` como si fuera `if en`.
- Afecta a `src/core/archive/format_rar.rs`, `src/core/archive/format_rar/tests.rs` y `tests/indicadores.rs`.
- El bloqueo de la cuota y el progreso devuelve un error y descarta la carpeta temporal. La salida del benchmark se permite solo en su prueba manual. El archivador evita la coincidencia de texto y el techo baja a nueve. Pasaron `cargo clippy --all-targets -- -D warnings` y `cargo test --test indicadores` en Windows.

<a id="err-35"></a>
### ERR-35 · Archivo RAR mixto clasifica un fallo de integridad en entrada sin cifrar como contraseña incorrecta
- **Afecta**: Usuario · **Severidad**: Media · **Origen**: auditoría de integración RAR v8.2.0 (2026-12-30) · **Evidencia**: confirmado · **Estado**: Resuelto
- **Qué pasa**: `extract_with_workers` calculaba `any_encrypted` sobre todo el archivo (`archive.entries().iter().any(|item| item.is_encrypted)`) y pasaba ese booleano global a `classify_extract_error(&msg, any_encrypted, had_password)`. En un archivo RAR mixto (con entradas cifradas y entradas sin cifrar), cuando el usuario introducía la contraseña válida (`had_password == true`) pero una entrada **no cifrada** estaba dañada y fallaba por CRC/tamaño/descompresión, `classify_extract_error` devolvía `CoreError::InvalidPassword` en vez de `CoreError::Archive`, volviendo a pedir contraseña indefinidamente para un archivo corrupto.
- **Dónde**: `src/core/archive/format_rar.rs` (`extract_with_workers`, `classify_extract_error`), `src/core/archive/format_rar/tests.rs` y `vendor/otter-unrar/src/lib.rs` (`RarExtractError`, `extract_all_detailed`, `extract_parallel_detailed`).
- **Prevención y cierre** (2026-12-30): añadido `RarExtractError { message, is_locked }` y los métodos `extract_all_detailed` / `extract_parallel_detailed` en `vendor/otter-unrar/src/lib.rs` (preservando `extract_all` y `extract_parallel` existentes) para propagar el flag `is_locked` de la entrada concreta que falló (incluyendo entradas `copy_of` en RAR5); `format_rar.rs` ahora invoca `extract_parallel_detailed` pasando `err.is_locked` a `classify_extract_error`, además de limpiar en sitio los búferes de contraseña con `zeroize_secret` en `RarArchive::Drop`, `ArchiverView` y `MiniArchiveView`. Tests de regresión: `rar3_mixed_archive_reports_per_entry_locked_flag` y `zeroize_secret_clears_in_place` en `vendor/otter-unrar/src/lib.rs`, y `rar_mixto_no_pide_contrasena_si_falla_crc_en_entrada_sin_cifrar` en `src/core/archive/format_rar/tests.rs`. Verificado en entorno Linux: `cargo test` en `vendor/otter-unrar --features accelerated` (41/41 en verde), `tests/indicadores.rs` (2/2 en verde), `cargo fmt --check`, `cargo clippy --target x86_64-pc-windows-gnu --all-targets -- -D warnings` y `--features ms-store` (0 advertencias); ejecución completa de `cargo test --locked` en Windows delegada al workflow `ci.yml`.
