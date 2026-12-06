use serde::{Deserialize, Serialize};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{ERROR_BUFFER_OVERFLOW, HANDLE, NO_ERROR};
#[cfg(target_pointer_width = "32")]
use windows::Win32::NetworkManagement::IpHelper::ICMP_ECHO_REPLY as EchoReplyStruct;
#[cfg(target_pointer_width = "64")]
use windows::Win32::NetworkManagement::IpHelper::ICMP_ECHO_REPLY32 as EchoReplyStruct;
use windows::Win32::NetworkManagement::IpHelper::{
    DNS_INTERFACE_SETTINGS, DNS_INTERFACE_SETTINGS_VERSION1, DNS_SETTING_IPV6,
    DNS_SETTING_NAMESERVER, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_MULTICAST, GetAdaptersAddresses,
    IP_ADAPTER_ADDRESSES_LH, IcmpCloseHandle, IcmpCreateFile, IcmpSendEcho,
    SetInterfaceDnsSettings,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::AF_UNSPEC;
use windows::core::GUID;
use winreg::RegKey;
use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ};

use crate::core::error::{CoreError, CoreResult};
use crate::core::platform::elevation;
use crate::core::platform::guid::parse_guid_strict;
use crate::core::platform::handles::SafeLibrary;
use crate::core::platform::json_file::{read_backup, write_backup};
use crate::core::platform::memory::AlignedBuf;
use crate::core::platform::mutex::NamedMutex;
use crate::core::platform::safe_fs::delete_verified_file;
use crate::core::platform::wide::to_wide_null;

const DNS_BACKUP_MUTEX: &str = r"Global\OtterSwiss_DnsBackup_Lock";
const MAX_DNS_BACKUP_BYTES: u64 = 512 * 1024;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const WIN11_MIN_BUILD: u32 = 22000;

pub const DNS_PRESETS: &[DnsPreset] = &[
    DnsPreset {
        id: "cloudflare",
        name: "Cloudflare (1.1.1.1)",
        ipv4_primary: "1.1.1.1",
        ipv4_secondary: "1.0.0.1",
        ipv6_primary: "2606:4700:4700::1111",
        ipv6_secondary: "2606:4700:4700::1001",
        doh_template: "https://cloudflare-dns.com/dns-query",
        privacy_notice: "Las consultas DNS se envían a Cloudflare (DNS plano UDP/TCP 53 o DoH en Windows 11).",
        privacy_notice_en: "DNS queries are sent to Cloudflare (plain DNS UDP/TCP 53 or DoH on Windows 11).",
    },
    DnsPreset {
        id: "quad9",
        name: "Quad9 (9.9.9.9)",
        ipv4_primary: "9.9.9.9",
        ipv4_secondary: "149.112.112.112",
        ipv6_primary: "2620:fe::fe",
        ipv6_secondary: "2620:fe::9",
        doh_template: "https://dns.quad9.net/dns-query",
        privacy_notice: "Las consultas DNS se envían a Quad9 (filtrado de dominios maliciosos; soporta DoH en Windows 11).",
        privacy_notice_en: "DNS queries are sent to Quad9 (blocks malicious domains; supports DoH on Windows 11).",
    },
    DnsPreset {
        id: "google",
        name: "Google Public DNS (8.8.8.8)",
        ipv4_primary: "8.8.8.8",
        ipv4_secondary: "8.8.4.4",
        ipv6_primary: "2001:4860:4860::8888",
        ipv6_secondary: "2001:4860:4860::8844",
        doh_template: "https://dns.google/dns-query",
        privacy_notice: "Las consultas DNS se envían a Google Public DNS (soporta DoH en Windows 11).",
        privacy_notice_en: "DNS queries are sent to Google Public DNS (supports DoH on Windows 11).",
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DnsPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub ipv4_primary: &'static str,
    pub ipv4_secondary: &'static str,
    pub ipv6_primary: &'static str,
    pub ipv6_secondary: &'static str,
    pub doh_template: &'static str,
    pub privacy_notice: &'static str,
    pub privacy_notice_en: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DnsBenchmarkResult {
    pub preset_id: &'static str,
    pub avg_latency_ms: Option<u32>,
    pub method: &'static str,
}

struct IcmpHandle(HANDLE);
impl Drop for IcmpHandle {
    fn drop(&mut self) {
        if !self.0.is_invalid() && !self.0.0.is_null() {
            // SAFETY: el handle ICMP es propio y se cierra una sola vez.
            unsafe {
                let _ = IcmpCloseHandle(self.0);
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkAdapterInfo {
    pub interface_guid: String,
    pub friendly_name: String,
    pub description: String,
    pub if_type: u32,
    pub current_ipv4_dns: String,
    pub current_ipv6_dns: String,
    pub is_virtual_or_vpn: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsAdapterSnapshot {
    pub interface_guid: String,
    pub friendly_name: String,
    pub previous_ipv4_nameserver: String,
    pub previous_ipv6_nameserver: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsBackupDocument {
    pub version: u32,
    pub adapters: Vec<DnsAdapterSnapshot>,
}

pub struct DnsManager {
    dns_backup_path: PathBuf,
}

impl DnsManager {
    pub fn new(secure_data_dir: &Path) -> Self {
        Self {
            dns_backup_path: secure_data_dir.join("dns_backup.json"),
        }
    }

    /// AR-07: abre el gestor sobre la carpeta de datos solo-admin.
    pub fn open_default() -> CoreResult<Self> {
        Ok(Self::new(
            &crate::core::security::data_dir::ensure_admin_only_data_dir()?,
        ))
    }

    /// AR-15: aplica `preset` (IPv4 e IPv6) a todos los adaptadores físicos activos, sin VPN ni virtuales.
    /// `NoActiveAdapters` si no hay ninguno. Devuelve a cuántos se aplicó.
    pub fn apply_preset_to_physical(&self, preset: &DnsPreset) -> CoreResult<usize> {
        self.apply_preset_to_physical_with_doh(preset, false)
    }

    /// Aplica `preset` a todos los adaptadores físicos y opcionalmente registra DNS sobre HTTPS (DoH)
    /// en Windows 11 (build >= 22000) mediante `netsh dns add encryption`.
    pub fn apply_preset_to_physical_with_doh(
        &self,
        preset: &DnsPreset,
        use_doh: bool,
    ) -> CoreResult<usize> {
        let guids: Vec<String> = list_active_adapters()?
            .into_iter()
            .filter(|a| !a.is_virtual_or_vpn)
            .map(|a| a.interface_guid)
            .collect();
        if guids.is_empty() {
            return Err(CoreError::NoActiveAdapters);
        }
        let count = self.apply_dns_to_selected(
            &guids,
            &format!("{},{}", preset.ipv4_primary, preset.ipv4_secondary),
            &format!("{},{}", preset.ipv6_primary, preset.ipv6_secondary),
        )?;
        if use_doh {
            enable_doh_for_preset(preset)?;
        }
        Ok(count)
    }

    pub fn apply_dns_to_selected(
        &self,
        selected_guids: &[String],
        ipv4_csv: &str,
        ipv6_csv: &str,
    ) -> CoreResult<usize> {
        elevation::require_elevated("Modificar servidores DNS de red")?;
        if selected_guids.is_empty() {
            return Err(CoreError::Validation(
                "Debe seleccionar al menos un adaptador de red".into(),
            ));
        }

        let active = list_active_adapters()?;
        let mut modified_count = 0usize;

        for raw_guid in selected_guids {
            let clean_guid = raw_guid.trim_matches(|c| c == '{' || c == '}');
            let guid_struct = parse_guid_strict(clean_guid)?;
            let adapter = active
                .iter()
                .find(|a| a.interface_guid.eq_ignore_ascii_case(clean_guid))
                .ok_or_else(|| {
                    CoreError::Validation(format!(
                        "El adaptador '{}' no está activo o no existe",
                        clean_guid
                    ))
                })?;

            let (prev_v4, prev_v6) = read_adapter_nameservers_strict(&adapter.interface_guid)?;
            self.record_adapter_before_apply(DnsAdapterSnapshot {
                interface_guid: adapter.interface_guid.clone(),
                friendly_name: adapter.friendly_name.clone(),
                previous_ipv4_nameserver: prev_v4,
                previous_ipv6_nameserver: prev_v6,
            })?;

            apply_interface_dns_typed(guid_struct, ipv4_csv, ipv6_csv)?;
            modified_count += 1;
        }

        flush_dns_cache();
        Ok(modified_count)
    }

    /// `true` si hay un respaldo de DNS pendiente de restaurar.
    pub fn has_backup(&self) -> bool {
        self.dns_backup_path.exists()
    }

    /// Restaura el DNS previo de cada adaptador del respaldo, IPv4 **e** IPv6 (vacío = automático).
    /// Los adaptadores que ya no existen se omiten; si alguno falla, el respaldo conserva solo los
    /// pendientes y se devuelve el error.
    pub fn restore_dns(&self) -> CoreResult<usize> {
        elevation::require_elevated("Restaurar servidores DNS previos")?;
        let _lock = NamedMutex::acquire_blocking(DNS_BACKUP_MUTEX)?;

        if !self.dns_backup_path.exists() {
            return Err(CoreError::backup_msg("No existe respaldo DNS activo"));
        }

        let doc = self.load_doc_unlocked()?;

        let mut restored = 0usize;
        let mut pending: Vec<DnsAdapterSnapshot> = Vec::new();
        let mut failures: Vec<String> = Vec::new();
        for snap in &doc.adapters {
            let clean = snap.interface_guid.trim_matches(|c| c == '{' || c == '}');
            if !interface_exists(clean) {
                // El adaptador se quitó (USB, VPN desinstalada): no queda nada que restaurar.
                continue;
            }
            let res = parse_guid_strict(clean).and_then(|g| {
                restore_interface_dns(
                    g,
                    &snap.previous_ipv4_nameserver,
                    &snap.previous_ipv6_nameserver,
                )
            });
            match res {
                Ok(()) => restored += 1,
                Err(e) => {
                    failures.push(format!("{}: {}", snap.friendly_name, e));
                    pending.push(snap.clone());
                }
            }
        }

        flush_dns_cache();
        if failures.is_empty() {
            delete_verified_file(&self.dns_backup_path)?;
            return Ok(restored);
        }

        self.save_doc_unlocked(&DnsBackupDocument {
            version: doc.version,
            adapters: pending,
        })?;
        Err(CoreError::dns_msg(format!(
            "Se restauraron {} adaptadores, pero {} fallaron y siguen en el respaldo: {}",
            restored,
            failures.len(),
            failures.join("; ")
        )))
    }

    /// Lee y valida el respaldo. Si existe y no se puede leer, falla; si trae servidores que no son
    /// direcciones válidas, falla (archivo manipulado).
    fn load_doc_unlocked(&self) -> CoreResult<DnsBackupDocument> {
        let doc: DnsBackupDocument = read_backup(
            &self.dns_backup_path,
            MAX_DNS_BACKUP_BYTES,
            "no se tocará el DNS para no perder la configuración original",
        )?
        .unwrap_or(DnsBackupDocument {
            version: 1,
            adapters: Vec::new(),
        });
        for a in &doc.adapters {
            parse_guid_strict(a.interface_guid.trim_matches(|c| c == '{' || c == '}'))?;
            validate_dns_csv(&a.previous_ipv4_nameserver, false)?;
            validate_dns_csv(&a.previous_ipv6_nameserver, true)?;
        }
        Ok(doc)
    }

    fn save_doc_unlocked(&self, doc: &DnsBackupDocument) -> CoreResult<()> {
        write_backup(&self.dns_backup_path, doc)
    }

    fn record_adapter_before_apply(&self, snap: DnsAdapterSnapshot) -> CoreResult<()> {
        let _lock = NamedMutex::acquire_blocking(DNS_BACKUP_MUTEX)?;
        let mut doc = self.load_doc_unlocked()?;

        // Si el adaptador ya está en el respaldo, se conserva su estado original (el primero).
        if !doc
            .adapters
            .iter()
            .any(|a| a.interface_guid.eq_ignore_ascii_case(&snap.interface_guid))
        {
            doc.adapters.push(snap);
        }
        self.save_doc_unlocked(&doc)
    }
}

fn ping_ipv4_once(ip: Ipv4Addr, timeout_ms: u32) -> Option<(u32, &'static str)> {
    // SAFETY: sin parámetros; el handle pasa al guardián que lo cierra.
    if let Ok(handle) = unsafe { IcmpCreateFile() } {
        let guard = IcmpHandle(handle);
        let dest_addr = u32::from_ne_bytes(ip.octets());
        let payload = [0x4F_u8; 32];
        let reply_size = std::mem::size_of::<EchoReplyStruct>() + payload.len() + 16;
        let mut reply_buf = AlignedBuf::zeroed(reply_size);

        // SAFETY: el handle ICMP es válido y los búferes de envío y respuesta tienen los tamaños que se pasan.
        let count = unsafe {
            IcmpSendEcho(
                guard.0,
                dest_addr,
                payload.as_ptr() as *const _,
                payload.len() as u16,
                None,
                reply_buf.as_mut_ptr() as *mut _,
                reply_size as u32,
                timeout_ms,
            )
        };

        if count > 0 {
            // SAFETY: datos de una lista enlazada que devolvió GetAdaptersAddresses en un AlignedBuf que sigue vivo.
            let reply = unsafe { &*(reply_buf.as_ptr() as *const EchoReplyStruct) };
            if reply.Status == 0 {
                return Some((reply.RoundTripTime, "ICMP"));
            }
        }
    }

    // Fallback TCP/53 si el router o firewall bloquea ICMP
    let addr = SocketAddr::new(IpAddr::V4(ip), 53);
    let started = Instant::now();
    if TcpStream::connect_timeout(&addr, Duration::from_millis(timeout_ms as u64)).is_ok() {
        return Some((started.elapsed().as_millis() as u32, "TCP:53"));
    }

    None
}

/// Hace ping en paralelo a todos los presets DNS (3 muestras cada uno) y devuelve su latencia promedio.
pub fn benchmark_dns_presets() -> Vec<DnsBenchmarkResult> {
    let handles: Vec<_> = DNS_PRESETS
        .iter()
        .map(|preset| {
            let id = preset.id;
            let ip_str = preset.ipv4_primary;
            thread::spawn(move || {
                let Ok(ipv4) = ip_str.parse::<Ipv4Addr>() else {
                    return DnsBenchmarkResult {
                        preset_id: id,
                        avg_latency_ms: None,
                        method: "N/A",
                    };
                };

                let mut samples = Vec::new();
                let mut used_method = "N/A";
                for _ in 0..3 {
                    if let Some((ms, method)) = ping_ipv4_once(ipv4, 800) {
                        samples.push(ms);
                        used_method = method;
                    }
                }

                let avg = if samples.is_empty() {
                    None
                } else {
                    let sum: u32 = samples.iter().sum();
                    Some((sum / samples.len() as u32).max(1))
                };

                DnsBenchmarkResult {
                    preset_id: id,
                    avg_latency_ms: avg,
                    method: used_method,
                }
            })
        })
        .collect();

    handles.into_iter().filter_map(|h| h.join().ok()).collect()
}

pub fn list_active_adapters() -> CoreResult<Vec<NetworkAdapterInfo>> {
    let mut size: u32 = 16 * 1024;
    let mut buf = AlignedBuf::zeroed(size as usize);

    loop {
        // SAFETY: el búfer es un AlignedBuf con la longitud que se informa.
        let ret = unsafe {
            GetAdaptersAddresses(
                AF_UNSPEC.0 as u32,
                GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST,
                None,
                Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH),
                &mut size,
            )
        };
        if ret == NO_ERROR.0 {
            break;
        }
        if ret == ERROR_BUFFER_OVERFLOW.0 {
            buf = AlignedBuf::zeroed(size as usize);
            continue;
        }
        return Err(CoreError::dns_msg(format!(
            "GetAdaptersAddresses falló con código {}",
            ret
        )));
    }

    let mut adapters = Vec::new();
    let mut current = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;

    while !current.is_null() {
        // SAFETY: datos de una lista enlazada que devolvió GetAdaptersAddresses en un AlignedBuf que sigue vivo.
        let item = unsafe { &*current };
        current = item.Next;

        if item.IfType == 24 || item.OperStatus != IfOperStatusUp {
            continue;
        }

        // SAFETY: datos de una lista enlazada que devolvió GetAdaptersAddresses en un AlignedBuf que sigue vivo.
        let guid_raw = unsafe { item.AdapterName.to_string() }.unwrap_or_default();
        let guid_clean = guid_raw.trim_matches(|c| c == '{' || c == '}').to_string();
        if parse_guid_strict(&guid_clean).is_err() {
            continue;
        }

        // SAFETY: datos de una lista enlazada que devolvió GetAdaptersAddresses en un AlignedBuf que sigue vivo.
        let friendly = unsafe { item.FriendlyName.to_string() }.unwrap_or_default();
        // SAFETY: datos de una lista enlazada que devolvió GetAdaptersAddresses en un AlignedBuf que sigue vivo.
        let desc = unsafe { item.Description.to_string() }.unwrap_or_default();
        let desc_lower = desc.to_ascii_lowercase();
        let friendly_lower = friendly.to_ascii_lowercase();

        let is_virtual_or_vpn = desc_lower.contains("hyper-v")
            || desc_lower.contains("vmware")
            || desc_lower.contains("virtualbox")
            || desc_lower.contains("wireguard")
            || desc_lower.contains("openvpn")
            || desc_lower.contains("tap-windows")
            || desc_lower.contains("wintun")
            || desc_lower.contains("vpn")
            || friendly_lower.contains("vethernet");

        let (v4_dns, v6_dns) = read_adapter_nameservers_from_registry(&guid_clean);

        adapters.push(NetworkAdapterInfo {
            interface_guid: guid_clean,
            friendly_name: friendly,
            description: desc,
            if_type: item.IfType,
            current_ipv4_dns: v4_dns,
            current_ipv6_dns: v6_dns,
            is_virtual_or_vpn,
        });
    }

    Ok(adapters)
}

fn read_adapter_nameservers_from_registry(guid_no_braces: &str) -> (String, String) {
    read_adapter_nameservers_strict(guid_no_braces).unwrap_or_default()
}

/// Lee el `NameServer` estático de IPv4 e IPv6. Una clave o valor ausente es «automático» (cadena vacía);
/// cualquier otro error se propaga, para no guardar en el respaldo un «DHCP» que no era tal.
fn read_adapter_nameservers_strict(guid_no_braces: &str) -> CoreResult<(String, String)> {
    let braced = format!("{{{}}}", guid_no_braces);
    let v4 = read_nameserver_value(&format!(
        r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\{}",
        braced
    ))?;
    let v6 = read_nameserver_value(&format!(
        r"SYSTEM\CurrentControlSet\Services\Tcpip6\Parameters\Interfaces\{}",
        braced
    ))?;
    Ok((v4, v6))
}

fn read_nameserver_value(path: &str) -> CoreResult<String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = match hklm.open_subkey_with_flags(path, KEY_READ) {
        Ok(k) => k,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
        Err(e) => {
            return Err(CoreError::Dns {
                message: format!(
                    "No se pudo leer la configuración DNS actual ({}): {}",
                    path, e
                ),
                source: Some(Box::new(e)),
            });
        }
    };
    match key.get_value::<String, _>("NameServer") {
        Ok(v) => Ok(normalize_dns_list(&v)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(CoreError::Dns {
            message: format!("No se pudo leer NameServer ({}): {}", path, e),
            source: Some(Box::new(e)),
        }),
    }
}

fn interface_exists(guid_no_braces: &str) -> bool {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(
            format!(
                r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\{{{}}}",
                guid_no_braces
            ),
            KEY_READ,
        )
        .is_ok()
}

/// Valida una lista `a,b` de servidores guardada en el respaldo. Vacía = automático.
fn validate_dns_csv(csv: &str, ipv6: bool) -> CoreResult<()> {
    for ip in csv.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if ipv6 {
            validate_ipv6_dns(ip)?;
        } else {
            validate_ipv4_dns(ip)?;
        }
    }
    Ok(())
}

fn normalize_dns_list(raw: &str) -> String {
    raw.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(",")
}

pub fn validate_dns_input(
    ipv4_primary: Option<&str>,
    ipv4_secondary: Option<&str>,
    ipv6_primary: Option<&str>,
    ipv6_secondary: Option<&str>,
) -> CoreResult<(String, String)> {
    let p4 = ipv4_primary.map(str::trim).filter(|s| !s.is_empty());
    let s4 = ipv4_secondary.map(str::trim).filter(|s| !s.is_empty());
    let p6 = ipv6_primary.map(str::trim).filter(|s| !s.is_empty());
    let s6 = ipv6_secondary.map(str::trim).filter(|s| !s.is_empty());

    if p4.is_none() && s4.is_some() {
        return Err(CoreError::Validation(
            "No se puede configurar DNS IPv4 secundario sin primario".into(),
        ));
    }
    if p6.is_none() && s6.is_some() {
        return Err(CoreError::Validation(
            "No se puede configurar DNS IPv6 secundario sin primario".into(),
        ));
    }
    if p4.is_none() && p6.is_none() {
        return Err(CoreError::Validation(
            "Debe especificar al menos un servidor DNS primario (IPv4 o IPv6)".into(),
        ));
    }

    let mut v4_list = Vec::new();
    if let Some(ip_str) = p4 {
        validate_ipv4_dns(ip_str)?;
        v4_list.push(ip_str);
    }
    if let Some(ip_str) = s4 {
        validate_ipv4_dns(ip_str)?;
        v4_list.push(ip_str);
    }

    let mut v6_list = Vec::new();
    if let Some(ip_str) = p6 {
        validate_ipv6_dns(ip_str)?;
        v6_list.push(ip_str);
    }
    if let Some(ip_str) = s6 {
        validate_ipv6_dns(ip_str)?;
        v6_list.push(ip_str);
    }

    Ok((v4_list.join(","), v6_list.join(",")))
}

fn validate_ipv4_dns(s: &str) -> CoreResult<()> {
    let ip: Ipv4Addr = s
        .parse()
        .map_err(|_| CoreError::Validation(format!("IPv4 inválida: '{}'", s)))?;
    if ip.is_unspecified() || ip.is_broadcast() || ip.is_loopback() || ip.is_multicast() {
        return Err(CoreError::Validation(format!(
            "Dirección IPv4 no válida como servidor DNS: '{}'",
            s
        )));
    }
    Ok(())
}

fn validate_ipv6_dns(s: &str) -> CoreResult<()> {
    let ip: Ipv6Addr = s
        .parse()
        .map_err(|_| CoreError::Validation(format!("IPv6 inválida: '{}'", s)))?;
    if ip.is_unspecified() || ip.is_loopback() || ip.is_multicast() {
        return Err(CoreError::Validation(format!(
            "Dirección IPv6 no válida como servidor DNS: '{}'",
            s
        )));
    }
    Ok(())
}

/// Fija IPv4 e IPv6 de forma explícita, aunque estén vacíos (= volver a automático).
/// Si IPv6 está deshabilitado en el adaptador (87 / 1168), se omite.
fn restore_interface_dns(interface_guid: GUID, ipv4_csv: &str, ipv6_csv: &str) -> CoreResult<()> {
    restore_dns_with(
        |csv, ipv6| set_family_dns(interface_guid, csv, ipv6),
        ipv4_csv,
        ipv6_csv,
    )
}

/// SYS-07: las dos familias se escriben siempre, también vacías (vacío = volver a automático por DHCP). `set` es la
/// llamada a Windows; aparte para poder probar la decisión sin tocar un adaptador.
fn restore_dns_with(
    mut set: impl FnMut(&str, bool) -> Result<(), u32>,
    ipv4_csv: &str,
    ipv6_csv: &str,
) -> CoreResult<()> {
    set(ipv4_csv, false).map_err(|code| {
        CoreError::dns_msg(format!(
            "SetInterfaceDnsSettings(IPv4) falló (código {})",
            code
        ))
    })?;
    match set(ipv6_csv, true) {
        Ok(()) | Err(87) | Err(1168) => Ok(()),
        Err(code) => Err(CoreError::dns_msg(format!(
            "SetInterfaceDnsSettings(IPv6) falló (código {})",
            code
        ))),
    }
}

fn set_family_dns(interface_guid: GUID, csv: &str, ipv6: bool) -> Result<(), u32> {
    let w = to_wide_null(csv);
    let mut flags = DNS_SETTING_NAMESERVER as u64;
    if ipv6 {
        flags |= DNS_SETTING_IPV6 as u64;
    }
    let settings = DNS_INTERFACE_SETTINGS {
        Version: DNS_INTERFACE_SETTINGS_VERSION1,
        Flags: flags,
        NameServer: windows::core::PWSTR(w.as_ptr() as *mut _),
        ..Default::default()
    };
    // SAFETY: el GUID es de un adaptador existente y las cadenas de servidores terminan en NUL y viven durante la llamada.
    let err = unsafe { SetInterfaceDnsSettings(interface_guid, &settings) };
    if err.0 != 0 { Err(err.0) } else { Ok(()) }
}

fn apply_interface_dns_typed(
    interface_guid: GUID,
    ipv4_csv: &str,
    ipv6_csv: &str,
) -> CoreResult<()> {
    let mut v4_applied = false;
    if !ipv4_csv.is_empty() || ipv6_csv.is_empty() {
        let v4_w = to_wide_null(ipv4_csv);
        let settings_v4 = DNS_INTERFACE_SETTINGS {
            Version: DNS_INTERFACE_SETTINGS_VERSION1,
            Flags: DNS_SETTING_NAMESERVER as u64,
            NameServer: windows::core::PWSTR(v4_w.as_ptr() as *mut _),
            ..Default::default()
        };
        // SAFETY: el GUID es de un adaptador existente y las cadenas de servidores terminan en NUL y viven durante la llamada.
        let err = unsafe { SetInterfaceDnsSettings(interface_guid, &settings_v4) };
        if err.0 != 0 {
            return Err(CoreError::dns_msg(format!(
                "SetInterfaceDnsSettings(IPv4) falló (código {})",
                err.0
            )));
        }
        v4_applied = true;
    }

    if !ipv6_csv.is_empty() {
        let v6_w = to_wide_null(ipv6_csv);
        let settings_v6 = DNS_INTERFACE_SETTINGS {
            Version: DNS_INTERFACE_SETTINGS_VERSION1,
            // DNS_SETTING_IPV6 = 0x0001, DNS_SETTING_NAMESERVER = 0x0002
            Flags: (DNS_SETTING_NAMESERVER | DNS_SETTING_IPV6) as u64,
            NameServer: windows::core::PWSTR(v6_w.as_ptr() as *mut _),
            ..Default::default()
        };
        // SAFETY: el GUID es de un adaptador existente y las cadenas de servidores terminan en NUL y viven durante la llamada.
        let err = unsafe { SetInterfaceDnsSettings(interface_guid, &settings_v6) };
        if err.0 != 0 {
            // Si IPv6 está deshabilitado en el adaptador (87 o 1168) y IPv4 ya se aplicó, no abortar
            if !(v4_applied && (err.0 == 87 || err.0 == 1168)) {
                return Err(CoreError::dns_msg(format!(
                    "SetInterfaceDnsSettings(IPv6) falló (código {})",
                    err.0
                )));
            }
        }
    }

    Ok(())
}

/// Comprueba si el equipo corre Windows 11 o superior (build >= 22000), necesario para DoH nativo.
#[must_use]
pub fn is_windows_11_or_newer() -> bool {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let Ok(key) =
        hklm.open_subkey_with_flags(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", KEY_READ)
    else {
        return false;
    };
    let Ok(build_str): Result<String, _> = key.get_value("CurrentBuildNumber") else {
        return false;
    };
    build_str
        .trim()
        .parse::<u32>()
        .is_ok_and(|b| b >= WIN11_MIN_BUILD)
}

/// Registra DNS sobre HTTPS (DoH) para las IPs de `preset` usando `netsh dns add encryption`.
pub fn enable_doh_for_preset(preset: &DnsPreset) -> CoreResult<()> {
    elevation::require_elevated("Activar DNS sobre HTTPS (DoH)")?;
    if !is_windows_11_or_newer() {
        return Err(CoreError::dns_msg(
            "DNS sobre HTTPS (DoH) nativo requiere Windows 11 (compilación 22000 o superior).",
        ));
    }
    let netsh = crate::core::platform::folders::system32_dir()
        .ok_or_else(|| CoreError::dns_msg("No se pudo localizar System32"))?
        .join("netsh.exe");

    for ip in [
        preset.ipv4_primary,
        preset.ipv4_secondary,
        preset.ipv6_primary,
        preset.ipv6_secondary,
    ] {
        let server_arg = format!("server={ip}");
        let tpl_arg = format!("dohtemplate={}", preset.doh_template);
        let out = Command::new(&netsh)
            .args([
                "dns",
                "add",
                "encryption",
                &server_arg,
                &tpl_arg,
                "autoupgrade=yes",
                "udpfallback=no",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(CoreError::sys(
                "No se pudo ejecutar netsh dns add encryption: ",
            ))?;
        if !out.status.success() {
            let msg = String::from_utf8_lossy(&out.stdout).trim().to_string();
            // Si la regla ya existía, netsh puede devolver error no crítico; si no, informar.
            if !msg.to_ascii_lowercase().contains("exist") {
                return Err(CoreError::dns_msg(format!(
                    "netsh DoH falló para {ip}: {msg}"
                )));
            }
        }
    }
    flush_dns_cache();
    Ok(())
}

fn flush_dns_cache() {
    if let Ok(lib) = SafeLibrary::load_system("dnsapi.dll") {
        // SAFETY: DnsFlushResolverCache no recibe parámetros; el puntero se resolvió de dnsapi.dll, que sigue cargada.
        unsafe {
            if let Some(proc) = lib.get_proc(b"DnsFlushResolverCache\0") {
                let func: unsafe extern "system" fn() -> i32 = std::mem::transmute(proc);
                let _ = func();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SYS-07: restaurar un adaptador que estaba en automático escribe IPv4 e IPv6 vacíos; IPv6 deshabilitado (87, 1168)
    /// no es un error, pero un fallo de IPv4 sí.
    #[test]
    fn restaurar_escribe_las_dos_familias() {
        let mut calls: Vec<(String, bool)> = Vec::new();
        restore_dns_with(
            |csv, ipv6| {
                calls.push((csv.to_string(), ipv6));
                Ok(())
            },
            "",
            "",
        )
        .expect("restaurar");
        assert_eq!(calls, vec![(String::new(), false), (String::new(), true)]);

        assert!(restore_dns_with(|_, ipv6| if ipv6 { Err(1168) } else { Ok(()) }, "", "").is_ok());
        assert!(restore_dns_with(|_, ipv6| if ipv6 { Err(5) } else { Ok(()) }, "", "").is_err());
        assert!(restore_dns_with(|_, ipv6| if ipv6 { Ok(()) } else { Err(87) }, "", "").is_err());
    }

    /// SYS-06: un respaldo de DNS dañado es un error y el archivo queda como estaba.
    #[test]
    fn respaldo_de_dns_danado_no_se_reinicia() {
        let dir = crate::core::test_util::TempDir::new("dns-roto");
        let manager = DnsManager::new(&dir.join(""));
        std::fs::write(&manager.dns_backup_path, b"{ roto").expect("escribir");
        assert!(manager.load_doc_unlocked().is_err());
        assert_eq!(
            std::fs::read(&manager.dns_backup_path).expect("leer"),
            b"{ roto"
        );
    }

    #[test]
    fn presets_son_validos() {
        for p in DNS_PRESETS {
            assert!(
                validate_dns_input(
                    Some(p.ipv4_primary),
                    Some(p.ipv4_secondary),
                    Some(p.ipv6_primary),
                    Some(p.ipv6_secondary)
                )
                .is_ok(),
                "{}",
                p.id
            );
        }
    }

    /// SEC-09: lo que no es un servidor DNS válido no se aplica.
    #[test]
    fn rechaza_direcciones_invalidas() {
        for bad in [
            "127.0.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "224.0.0.1",
            "1.1.1",
            "evil",
        ] {
            assert!(
                validate_dns_input(Some(bad), None, None, None).is_err(),
                "{}",
                bad
            );
        }
        for bad in ["::1", "::", "ff02::1"] {
            assert!(
                validate_dns_input(None, None, Some(bad), None).is_err(),
                "{}",
                bad
            );
        }
        assert!(validate_dns_input(None, Some("1.1.1.1"), None, None).is_err());
        assert!(validate_dns_input(None, None, None, None).is_err());
        assert!(validate_dns_csv("1.1.1.1, 8.8.8.8", false).is_ok());
        assert!(validate_dns_csv("1.1.1.1,127.0.0.1", false).is_err());
    }
}
